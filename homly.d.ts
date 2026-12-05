export type JsonValue = null | boolean | number | string | readonly JsonValue[] | JsonObject;
export interface JsonObject {
  readonly [key: string]: JsonValue;
}

export interface Signal<T> {
  get(): T;
  set(value: T): void;
  subscribe(fn: (value: T) => void, signal?: AbortSignal | null): void;
}

export interface ComputedSignal<T> extends Pick<Signal<T>, 'get' | 'subscribe'> {
  set(value: never): never;
}

export interface ResourceOptions<T> {
  initial?: T | null;
  debounce?: number;
  sync?: boolean;
}

export interface ResourceHandle {
  refresh(): Promise<void>;
}

export interface StoreLike {
  readonly state: object;
  readonly signals: object;
}

type Key<S> = Extract<keyof S, string>;
type Values<S, K extends readonly Key<S>[]> = { -readonly [I in keyof K]: S[K[I]] };
type ReadSignal = Pick<Signal<unknown>, 'get' | 'subscribe'>;
type SignalValues<D extends readonly ReadSignal[]> = {
  -readonly [I in keyof D]: ReturnType<D[I]['get']>;
};

export interface Store<S extends object = Record<string, unknown>> extends StoreLike {
  readonly state: S;
  readonly signals: { readonly [K in keyof S]: Signal<S[K]> };
  computed<K extends readonly Key<S>[], T>(
    name: string,
    keys: readonly [...K],
    compute: (...values: Values<S, K>) => T,
  ): ComputedSignal<T>;
  resource<K extends readonly Key<S>[], T>(
    name: string,
    keys: readonly [...K],
    fetcher: (...args: [...Values<S, K>, { signal: AbortSignal }]) => T | PromiseLike<T>,
    options?: ResourceOptions<T>,
  ): ResourceHandle;
}

export interface DispatcherContext {
  signal?: AbortSignal;
  host?: HTMLElement;
  [key: string]: unknown;
}

export interface ActionContext<Row extends object = Record<string, unknown>> extends DispatcherContext {
  event: Event;
  item?: Store<Row>;
  formData?: FormData;
}

export type Actions<Row extends object = Record<string, unknown>> = Record<
  string,
  (target: HTMLElement, context: ActionContext<Row>) => unknown
>;

export interface HeadTags {
  title?: string | null;
  canonical?: string | null;
  jsonld?: JsonValue;
  [name: string]: JsonValue | undefined;
}

export class Homly {
  static templateCache: Map<string, string>;
  static pendingRequests: Map<string, Promise<string>>;
  static listItems: WeakMap<HTMLElement, StoreLike>;
  static messages: { loadError: string };
  static styleMode: 'inline' | null;
  static styleNonce: string | null;

  static loadTemplate(url: string): Promise<string>;
  static createStore<S extends object>(initialState: S): Store<S>;
  static computed<D extends readonly ReadSignal[], T>(
    dependencies: readonly [...D],
    compute: (...values: SignalValues<D>) => T,
    signal?: AbortSignal | null,
    label?: string,
  ): ComputedSignal<T>;
  static bindView(
    container: HTMLElement,
    store: StoreLike,
    signal?: AbortSignal | null,
    ownRow?: Element | null,
    fallback?: StoreLike['signals'] | null,
  ): void;
  static bindList(container: HTMLElement, store?: StoreLike | null, signal?: AbortSignal | null): void;
  static bindQuery<S extends object>(store: Store<S>, keys: readonly Key<S>[], signal?: AbortSignal | null): void;
  static initial<S extends object = Record<string, never>>(host: HTMLElement, defaults?: S): S;
  static head(tags: HeadTags): void;
  static attachDispatcher<Row extends object>(
    container: HTMLElement,
    actions: Actions<Row>,
    context?: DispatcherContext,
  ): void;
}

export class HomlyComponent<
  S extends object = Record<string, unknown>,
  Row extends object = Record<string, unknown>,
> extends HTMLElement {
  constructor();
  readonly controller: AbortController;
  readonly signal: AbortSignal;
  readonly ready: Promise<void>;

  connectedCallback(): Promise<void>;
  connectedMoveCallback(): void;
  disconnectedCallback(): void;
  renderError(error: unknown): void;

  get templateUrl(): string | null;
  get styleUrl(): string | null;
  get styles(): string | null;
  get basePath(): string | null;
  get template(): (() => string) | null;
  get store(): Store<S> | null;
  get actions(): Actions<Row> | null;
  get globalStores(): readonly StoreLike[] | null;

  onMount?(): void;
  onActivate?(): void;
  onDeactivate?(): void;
  onUnmount?(): void;
}

export interface RouterOptions {
  keepAlive?: boolean;
}
export type RouteLoader = () => unknown | PromiseLike<unknown>;
export interface Route {
  tag: string;
  loader: RouteLoader | null;
}
export interface CachedRoute {
  el: HTMLElement;
  scrollY: number;
}

export class HomlyRouter {
  constructor(rootId: string, options?: RouterOptions);
  root: HTMLElement;
  routes: Record<string, Route>;
  keepAlive: boolean;
  alive: Map<string, CachedRoute>;
  prefetched: Set<Route>;
  current: string | null;

  add(path: string, componentTag: string, loader?: RouteLoader | null): void;
  prefetch(path: string): void;
  static matchRoute(pattern: string, path: string): Record<string, string> | null;
  navigate(to: string): Promise<void>;
  handleRoute(path: string): Promise<void>;
  evict(path: string): void;
  start(): void;
}

declare global {
  var HOM_DEBUG: boolean | 'verbose' | undefined;
  interface HTMLElementEventMap {
    'homly:hydrated': CustomEvent<void>;
    'homly:action-error': CustomEvent<{ name: string; error: unknown }>;
  }
  interface WindowEventMap {
    'homly:navigate': Event;
  }
}
