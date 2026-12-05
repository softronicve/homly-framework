// Run after building the raw wasm32-unknown-unknown library without --features wasm.
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';

const wasmPath = process.argv[2] ?? 'target/wasm32-unknown-unknown/release/homly_ssr.wasm';
const module = new WebAssembly.Module(readFileSync(wasmPath));
assert.deepEqual(WebAssembly.Module.imports(module), []);
const {
  memory,
  homly_ssr_alloc: alloc,
  homly_ssr_free_buffer: free,
  homly_ssr_render: render,
  homly_ssr_free_string: freeString,
} = new WebAssembly.Instance(module).exports;

function call(...args) {
  const buffers = [];
  try {
    for (const arg of args) {
      if (arg === null) {
        buffers.push([0, 0]);
        continue;
      }
      const bytes = new TextEncoder().encode(arg + '\0');
      const ptr = alloc(bytes.length);
      assert.notEqual(ptr, 0);
      buffers.push([ptr, bytes.length]);
      new Uint8Array(memory.buffer).set(bytes, ptr);
    }
    const response = render(...buffers.map(([ptr]) => ptr));
    try {
      const view = new Uint8Array(memory.buffer);
      const end = view.indexOf(0, response);
      assert.notEqual(end, -1, 'response must be NUL-terminated');
      return JSON.parse(new TextDecoder().decode(view.subarray(response, end)));
    } finally {
      freeString(response);
    }
  } finally {
    for (const [ptr, len] of buffers) free(ptr, len);
  }
}

assert.equal(alloc(0), 0);
assert.equal(alloc(0xffffffff), 0);
for (const len of [1, 5, 16, 18, 100]) {
  const ptr = alloc(len);
  assert.notEqual(ptr, 0);
  free(ptr, len);
}

assert.deepEqual(call('<b data-bind="x"></b>', '{"x":"&"}', '{"seed":false}'), {
  ok: true,
  html: '<b data-bind="x">&amp;</b>',
});
assert.equal(call(null, '{}', '{}').ok, false);
assert.equal(call('', '[]', '{}').ok, false);
assert.deepEqual(call('<p></p>', '{}', '{"max_template_bytes":6}'), {
  ok: false,
  error: 'render limit exceeded: max_template_bytes (6)',
  error_code: 'limit_exceeded',
  limit: 'max_template_bytes',
});
console.log('✓ homly-ssr Wasm: exports, render, errors and linear memory');
