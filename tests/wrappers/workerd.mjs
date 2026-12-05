import wasm from './homly_ssr.wasm';
import { createRenderer, RenderError } from './renderer.mjs';

const renderer = createRenderer(wasm);
export default {
  test() {
    if (renderer.render('<b data-bind="x"></b>', { x: 'á&' }, { seed: false }) !== '<b data-bind="x">á&amp;</b>') {
      throw new Error('Workers binding produced unexpected HTML');
    }
    let limit;
    try {
      renderer.render('<template data-for="items" data-key="id"><li></li></template>',
        { items: [{ id: 1 }] }, { max_loop_items: 0 });
    } catch (error) {
      if (!(error instanceof RenderError) || error.code !== 'limit_exceeded') throw error;
      limit = error.limit;
    }
    if (limit !== 'max_loop_items' || renderer.render('<p>x</p>', {}, { seed: false }) !== '<p>x</p>') {
      throw new Error('Workers binding failed the limit and recovery check');
    }
  },
};
