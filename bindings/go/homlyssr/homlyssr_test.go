package homlyssr_test

import (
	"context"
	"errors"
	"fmt"
	"os"
	"slices"
	"strings"
	"sync"
	"sync/atomic"
	"testing"
	"time"

	"github.com/softronicve/homly-framework/v2/bindings/go/homlyssr"
	"github.com/tetratelabs/wazero/api"
	"github.com/tetratelabs/wazero/experimental"
)

func readWasm(t *testing.T) []byte {
	t.Helper()
	path := os.Getenv("HOMLY_SSR_WASM")
	if path == "" {
		path = "../../../target/wasm32-unknown-unknown/release/homly_ssr.wasm"
	}
	wasm, err := os.ReadFile(path)
	if err != nil {
		t.Fatal(err)
	}
	return wasm
}

func TestRenderAndRecoverAfterLimit(t *testing.T) {
	ctx := context.Background()
	engine, err := homlyssr.New(ctx, readWasm(t))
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
	if err := engine.Close(ctx); err != nil {
		t.Fatal(err)
	}
	if _, err := engine.Render(ctx, "", nil, homlyssr.Options{}); err == nil {
		t.Fatal("closed renderer accepted a render")
	}
}

func TestConcurrentRenderIsolation(t *testing.T) {
	const workers = 32
	const template = "<p data-bind=\"x\"></p>"
	memories := make(chan api.Memory, workers)
	startRender := make(chan struct{})
	var entries atomic.Int32
	// Hold the first wave at the Wasm entrypoint to prove that the wrapper
	// runs all calls in parallel and each owns a distinct linear memory.
	listener := experimental.FunctionListenerFactoryFunc(func(def api.FunctionDefinition) experimental.FunctionListener {
		if !slices.Contains(def.ExportNames(), "homly_ssr_render") {
			return nil
		}
		return experimental.FunctionListenerFunc(func(_ context.Context, module api.Module, _ api.FunctionDefinition, _ []uint64, _ experimental.StackIterator) {
			if entries.Add(1) <= workers {
				memories <- module.Memory()
				<-startRender
			}
		})
	})
	ctx := experimental.WithFunctionListenerFactory(t.Context(), listener)
	engine, err := homlyssr.New(ctx, readWasm(t))
	if err != nil {
		t.Fatal(err)
	}
	t.Cleanup(func() {
		if err := engine.Close(context.Background()); err != nil {
			t.Error(err)
		}
	})

	seed := false
	var group sync.WaitGroup
	for tenant := range workers {
		group.Go(func() {
			for request := range 8 {
				marker := fmt.Sprintf("tenant-%02d/request-%02d/", tenant, request)
				state := map[string]any{"x": strings.Repeat(marker+"á&", 128)}
				want := "<p data-bind=\"x\">" + strings.Repeat(marker+"á&amp;", 128) + "</p>"
				got, err := engine.Render(ctx, template, state, homlyssr.Options{Seed: &seed})
				if err != nil || got != want {
					t.Errorf("%s incorrect render (len=%d): %v", marker, len(got), err)
					return
				}
			}
		})
	}
	timer := time.NewTimer(15 * time.Second)
	defer timer.Stop()
	seen := make(map[api.Memory]struct{}, workers)
collect:
	for range workers {
		select {
		case memory := <-memories:
			if _, duplicate := seen[memory]; duplicate {
				t.Error("concurrent renders shared a linear memory")
			}
			seen[memory] = struct{}{}
		case <-timer.C:
			t.Errorf("only %d of %d renders entered Wasm concurrently", len(seen), workers)
			break collect
		}
	}
	close(startRender)
	group.Wait()
}
