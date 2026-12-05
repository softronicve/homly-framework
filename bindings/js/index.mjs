const encoder = new TextEncoder();
const decoder = new TextDecoder('utf-8', { fatal: true });

export class RenderError extends Error {
  constructor(message, code, limit) {
    super(message);
    this.name = 'RenderError';
    this.code = code;
    this.limit = limit;
  }
}

/** Load the verified raw Homly WASM binary once per isolate or server process. */
export function createRenderer(wasm) {
  const module = wasm instanceof WebAssembly.Module ? wasm : new WebAssembly.Module(wasm);
  const {
    memory,
    homly_ssr_alloc: allocate,
    homly_ssr_free_buffer: freeBuffer,
    homly_ssr_render: render,
    homly_ssr_free_string: freeString,
  } = new WebAssembly.Instance(module).exports;

  if (!(memory instanceof WebAssembly.Memory) || [allocate, freeBuffer, render, freeString].some(fn => typeof fn !== 'function')) {
    throw new TypeError('Expected a raw Homly SSR WebAssembly module');
  }

  return {
    render(template, state = {}, options = {}) {
      if (template.includes('\0')) throw new TypeError('The template contains a NUL byte');
      const payload = [
        [encoder.encode(template), 'max_template_bytes', options.max_template_bytes ?? 262144],
        [encoder.encode(JSON.stringify(state)), 'max_state_bytes', options.max_state_bytes ?? 1048576],
        [encoder.encode(JSON.stringify(options)), 'max_options_bytes', 4096],
      ];
      const buffers = [];
      let response = 0;
      try {
        for (const [bytes, limit, maximum] of payload) {
          if (Number.isSafeInteger(maximum) && maximum >= 0 && bytes.length > maximum) {
            throw new RenderError('render limit exceeded: ' + limit + ' (' + maximum + ')', 'limit_exceeded', limit);
          }
          const length = bytes.length + 1;
          const offset = allocate(length) >>> 0;
          if (!offset) throw new RenderError('Could not allocate WebAssembly input');
          buffers.push([offset, length]);
          const view = new Uint8Array(memory.buffer);
          view.set(bytes, offset);
          view[offset + bytes.length] = 0;
        }
        response = render(...buffers.map(([offset]) => offset)) >>> 0;
        if (!response) throw new RenderError('Homly SSR returned a null response');
        const output = new Uint8Array(memory.buffer);
        const end = output.indexOf(0, response);
        if (end < 0) throw new RenderError('Homly SSR returned an unterminated response');
        const result = JSON.parse(decoder.decode(output.subarray(response, end)));
        if (result.ok === true && typeof result.html === 'string') return result.html;
        if (result.ok === false && typeof result.error === 'string') {
          throw new RenderError(result.error, result.error_code, result.limit);
        }
        throw new RenderError('Homly SSR returned a malformed response');
      } finally {
        if (response) freeString(response);
        for (const [offset, length] of buffers) freeBuffer(offset, length);
      }
    },
  };
}
