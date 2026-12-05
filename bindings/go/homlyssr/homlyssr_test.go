package homlyssr_test

import (
	"context"
	"errors"
	"os"
	"strings"
	"sync"
	"testing"

	"github.com/softronicve/homly-framework/v2/bindings/go/homlyssr"
)

func TestRenderAndRecoverAfterLimit(t *testing.T) {
	path := os.Getenv("HOMLY_SSR_WASM")
	if path == "" {
		path = "../../../target/wasm32-unknown-unknown/release/homly_ssr.wasm"
	}
	wasm, err := os.ReadFile(path)
	if err != nil {
		t.Fatal(err)
	}
	ctx := context.Background()
	engine, err := homlyssr.New(ctx, wasm)
	if err != nil {
		t.Fatal(err)
	}
	defer engine.Close(ctx)
	seed := false
	content := strings.Repeat("á&", 80_000)
	html, err := engine.Render(ctx, "<p data-bind=\"x\"></p>", map[string]any{"x": content}, homlyssr.Options{Seed: &seed})
	if err != nil || html != "<p data-bind=\"x\">"+strings.Repeat("á&amp;", 80_000)+"</p>" {
		t.Fatalf("large UTF-8 render: len=%d err=%v", len(html), err)
	}
	zero := uint32(0)
	_, err = engine.Render(ctx, "<template data-for=\"items\" data-key=\"id\"><li></li></template>",
		map[string]any{"items": []any{map[string]any{"id": 1}}}, homlyssr.Options{MaxLoopItems: &zero})
	var limit *homlyssr.RenderError
	if !errors.As(err, &limit) || limit.Code != "limit_exceeded" || limit.Limit != "max_loop_items" {
		t.Fatalf("expected typed loop limit, got %v", err)
	}
	canceled, cancel := context.WithCancel(ctx)
	cancel()
	if _, err := engine.Render(canceled, "", nil, homlyssr.Options{}); !errors.Is(err, context.Canceled) {
		t.Fatalf("expected cancellation, got %v", err)
	}
	var group sync.WaitGroup
	for range 3 {
		group.Go(func() {
			html, err := engine.Render(ctx, "<p>x</p>", nil, homlyssr.Options{Seed: &seed})
			if err != nil || html != "<p>x</p>" {
				t.Errorf("concurrent render: %q %v", html, err)
			}
		})
	}
	group.Wait()
	if err := engine.Close(ctx); err != nil {
		t.Fatal(err)
	}
	if _, err := engine.Render(ctx, "", nil, homlyssr.Options{}); err == nil {
		t.Fatal("closed renderer accepted a render")
	}
}
