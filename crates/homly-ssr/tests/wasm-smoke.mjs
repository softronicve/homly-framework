import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { createRenderer, RenderError } from '../../../bindings/js/index.mjs';

const path = process.argv[2] ?? 'target/wasm32-unknown-unknown/release/homly_ssr.wasm';
const bytes = readFileSync(path);
const module = new WebAssembly.Module(bytes);
assert.deepEqual(WebAssembly.Module.imports(module), []);
for (const input of [bytes, module]) {
  const engine = createRenderer(input);
  assert.equal(
    engine.render('<p data-bind="x"></p>', { x: 'á&'.repeat(80000) }, { seed: false }),
    '<p data-bind="x">' + 'á&amp;'.repeat(80000) + '</p>',
  );
  assert.throws(() => engine.render(
    '<template data-for="items" data-key="id"><li></li></template>',
    { items: [{ id: 1 }] },
    { max_loop_items: 0 },
  ), (error) => error instanceof RenderError && error.code === 'limit_exceeded' && error.limit === 'max_loop_items');
  assert.throws(() => engine.render('<p>x</p>', {}, { max_template_bytes: 1 }),
    (error) => error instanceof RenderError && error.limit === 'max_template_bytes');
  assert.equal(engine.render('<p>x</p>', {}, { seed: false }), '<p>x</p>');
}
console.log('✓ Homly SSR JS: bytes, WebAssembly.Module, UTF-8, limits and recovery');
