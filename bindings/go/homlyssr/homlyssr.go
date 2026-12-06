// Package homlyssr runs verified raw Homly SSR WebAssembly assets via wazero.
package homlyssr

import (
	"bytes"
	"context"
	"encoding/json"
	"errors"
	"fmt"
	"strings"
	"sync"
	"unicode/utf8"

	"github.com/tetratelabs/wazero"
	"github.com/tetratelabs/wazero/api"
)

// Options are applied per render. Nil leaves that setting at the engine default.
type Options struct {
	Seed             *bool   `json:"seed,omitempty"`
	Local            bool    `json:"local,omitempty"`
	MaxTemplateBytes *uint32 `json:"max_template_bytes,omitempty"`
	MaxStateBytes    *uint32 `json:"max_state_bytes,omitempty"`
	MaxLoopItems     *uint32 `json:"max_loop_items,omitempty"`
	MaxNestingDepth  *uint32 `json:"max_nesting_depth,omitempty"`
}

// RenderError carries a diagnostic and, for limits, the machine-readable code and name.
type RenderError struct {
	Message string
	Code    string
	Limit   string
}

func (e *RenderError) Error() string { return e.Message }

const (
	maxConcurrentRenders = 32
	maxIdleInstances     = 8
	maxIdleMemoryBytes   = 8 << 20
)

// Renderer compiles WASM once. Concurrent calls each lease a separate instance.
type Renderer struct {
	mu       sync.RWMutex
	runtime  wazero.Runtime
	compiled wazero.CompiledModule
	slots    chan struct{}
	idle     chan api.Module
}

// New compiles the raw binary already verified by the application.
func New(ctx context.Context, wasm []byte) (*Renderer, error) {
	// The verified renderer bounds guest work. Wazero's interrupt checks add
	// a host transition to hot loops, so check the context at the call boundary.
	config := wazero.NewRuntimeConfig().WithMemoryLimitPages(2048)
	runtime := wazero.NewRuntimeWithConfig(ctx, config)
	compiled, err := runtime.CompileModule(ctx, wasm)
	if err != nil {
		_ = runtime.Close(context.WithoutCancel(ctx))
		return nil, err
	}
	return &Renderer{
		runtime:  runtime,
		compiled: compiled,
		slots:    make(chan struct{}, maxConcurrentRenders),
		idle:     make(chan api.Module, maxIdleInstances),
	}, nil
}

// Render binds a JSON object to an HTML template. The state may be nil for an empty object.
func (r *Renderer) Render(ctx context.Context, template string, state map[string]any, opts Options) (string, error) {
	if r.slots == nil {
		return "", errors.New("homly SSR renderer is closed")
	}
	if err := ctx.Err(); err != nil {
		return "", err
	}
	if !utf8.ValidString(template) || strings.ContainsRune(template, 0) {
		return "", errors.New("template must be UTF-8 without NUL")
	}
	if state == nil {
		state = map[string]any{}
	}
	var stateBuffer bytes.Buffer
	encodeState := json.NewEncoder(&stateBuffer)
	encodeState.SetEscapeHTML(false)
	if err := encodeState.Encode(state); err != nil {
		return "", err
	}
	jsonState := bytes.TrimSuffix(stateBuffer.Bytes(), []byte("\n"))
	jsonOptions, err := json.Marshal(opts)
	if err != nil {
		return "", err
	}
	inputs := [][]byte{[]byte(template), jsonState, jsonOptions}
	maxima := []uint32{valueOr(opts.MaxTemplateBytes, 262144), valueOr(opts.MaxStateBytes, 1048576), 4096}
	for i, limit := range []string{"max_template_bytes", "max_state_bytes", "max_options_bytes"} {
		if uint64(len(inputs[i])) > uint64(maxima[i]) {
			return "", &RenderError{Message: fmt.Sprintf("render limit exceeded: %s (%d)", limit, maxima[i]), Code: "limit_exceeded", Limit: limit}
		}
	}

	select {
	case r.slots <- struct{}{}:
	case <-ctx.Done():
		return "", ctx.Err()
	}
	defer func() { <-r.slots }()

	// RLock only coordinates lifetime with Close. Every render uses its own memory.
	r.mu.RLock()
	defer r.mu.RUnlock()
	if r.runtime == nil {
		return "", errors.New("homly SSR renderer is closed")
	}
	if err := ctx.Err(); err != nil {
		return "", err
	}
	instance, err := r.acquire(ctx)
	if err != nil {
		return "", err
	}
	cleanup := context.WithoutCancel(ctx)
	reusable := false
	defer func() {
		if reusable && instance.Memory().Size() <= maxIdleMemoryBytes {
			select {
			case r.idle <- instance:
				return
			default:
			}
		}
		_ = instance.Close(cleanup)
	}()
	html, err := call(ctx, cleanup, instance, inputs)
	reusable = err == nil
	if ctx.Err() != nil {
		return "", ctx.Err()
	}
	return html, err
}

func (r *Renderer) acquire(ctx context.Context) (api.Module, error) {
	select {
	case instance := <-r.idle:
		return instance, nil
	default:
		return r.runtime.InstantiateModule(ctx, r.compiled, wazero.NewModuleConfig().WithName(""))
	}
}

func call(ctx, cleanup context.Context, module api.Module, inputs [][]byte) (html string, err error) {
	memory := module.Memory()
	allocate := module.ExportedFunction("homly_ssr_alloc")
	freeBuffer := module.ExportedFunction("homly_ssr_free_buffer")
	render := module.ExportedFunction("homly_ssr_render")
	freeString := module.ExportedFunction("homly_ssr_free_string")
	if memory == nil || allocate == nil || freeBuffer == nil || render == nil || freeString == nil {
		return "", errors.New("expected a raw Homly SSR WebAssembly module")
	}

	release := func(function api.Function, args ...uint64) {
		if _, freeErr := function.Call(cleanup, args...); freeErr != nil {
			html = ""
			err = errors.Join(err, fmt.Errorf("release WebAssembly allocation: %w", freeErr))
		}
	}
	offsets := make([]uint64, 0, len(inputs))
	for _, input := range inputs {
		if uint64(len(input)) >= uint64(^uint32(0)) {
			return "", errors.New("input is too large for WebAssembly memory")
		}
		length := uint64(len(input)) + 1
		result, err := allocate.Call(ctx, length)
		if err != nil {
			return "", err
		}
		if len(result) != 1 || result[0] == 0 {
			return "", errors.New("could not allocate WebAssembly input")
		}
		offset := result[0]
		defer release(freeBuffer, offset, length)
		if !memory.Write(uint32(offset), input) || !memory.WriteByte(uint32(offset+length-1), 0) {
			return "", errors.New("WebAssembly input is out of bounds")
		}
		offsets = append(offsets, offset)
	}
	result, err := render.Call(ctx, offsets...)
	if err != nil {
		return "", err
	}
	if len(result) != 1 || result[0] == 0 || result[0] >= uint64(memory.Size()) {
		return "", errors.New("Homly SSR returned an invalid response address")
	}
	defer release(freeString, result[0])

	// Read the current memory after render, which may have grown it.
	offset := uint32(result[0])
	data, ok := memory.Read(offset, memory.Size()-offset)
	if !ok {
		return "", errors.New("Homly SSR response is out of bounds")
	}
	end := bytes.IndexByte(data, 0)
	if end < 0 || !utf8.Valid(data[:end]) {
		return "", errors.New("Homly SSR returned an invalid UTF-8 response")
	}
	var response struct {
		OK    *bool   `json:"ok"`
		HTML  *string `json:"html"`
		Error *string `json:"error"`
		Code  string  `json:"error_code"`
		Limit string  `json:"limit"`
	}
	if err := json.Unmarshal(data[:end], &response); err != nil {
		return "", err
	}
	if response.OK != nil && *response.OK && response.HTML != nil {
		return *response.HTML, nil
	}
	if response.OK != nil && !*response.OK && response.Error != nil {
		return "", &RenderError{Message: *response.Error, Code: response.Code, Limit: response.Limit}
	}
	return "", errors.New("Homly SSR returned a malformed response")
}

// Close waits for active renders, then releases the compiled module and runtime.
func (r *Renderer) Close(ctx context.Context) error {
	r.mu.Lock()
	defer r.mu.Unlock()
	if r.runtime == nil {
		return nil
	}
	err := r.runtime.Close(ctx)
	r.runtime = nil
	r.compiled = nil
	r.idle = nil
	return err
}

func valueOr(value *uint32, fallback uint32) uint32 {
	if value == nil {
		return fallback
	}
	return *value
}
