import type { JsonObject } from '../../homly.js';

export type {
  ActionContext, Actions, CachedRoute, ComputedSignal, DispatcherContext, HeadTags,
  Homly, HomlyComponent, HomlyRouter, JsonObject, JsonValue, ResourceHandle,
  ResourceOptions, Route, RouteLoader, RouterOptions, Signal, Store, StoreLike,
} from '../../homly.js';

export interface RenderOptions {
  seed?: boolean;
  local?: boolean;
  max_template_bytes?: number;
  max_state_bytes?: number;
  max_loop_items?: number;
  max_nesting_depth?: number;
}

export type LimitName =
  | 'max_template_bytes' | 'max_state_bytes' | 'max_loop_items' | 'max_nesting_depth'
  | 'max_options_bytes' | 'max_rendered_bytes' | 'max_rendered_nodes';

export class RenderError extends Error {
  constructor(message: string, code?: string, limit?: LimitName);
  readonly code: string | undefined;
  readonly limit: LimitName | undefined;
}

export interface Renderer {
  render(template: string, state?: JsonObject, options?: RenderOptions): string;
}

export function createRenderer(wasm: BufferSource | WebAssembly.Module): Renderer;
