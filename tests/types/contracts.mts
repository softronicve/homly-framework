import { Homly, HomlyComponent, HomlyRouter } from 'homly-framework';
import type { Actions, Store } from 'homly-framework';
import { createRenderer, RenderError } from 'homly-framework/ssr';
import { createRenderer as direct } from '../../bindings/js/index.mjs';
import type { HomlyComponent as BrowserComponent, RenderOptions } from '../../bindings/js/index.mjs';

class Counter extends HomlyComponent<{ count: number; kind: string }, { id: string }> {
  private readonly counter = Homly.createStore({ count: 0, kind: 'home' });

  override get store(): Store<{ count: number; kind: string }> {
    return this.counter;
  }

  override get actions(): Actions<{ id: string }> {
    return { next: (_, { item, event }) => { this.store.state.count++; return item?.state.id ?? event.type; } };
  }

  override onMount(): void {
    Homly.bindQuery(this.store, ['count'], this.signal);
    this.store.computed('label', ['kind', 'count'], (kind, count) => kind + count.toFixed());
    this.store.resource('project', ['kind', 'count'], async (kind, count, { signal }) => {
      return (await fetch('/api/' + kind + '/' + count.toFixed(), { signal })).text();
    }).refresh();
    Homly.computed([this.store.signals.count], count => count.toFixed());
  }
}

const component: BrowserComponent<{ count: number; kind: string }, { id: string }> = new Counter();
component.ready.then(() => component.styleUrl);
const router = new HomlyRouter('root', { keepAlive: true });
router.add('/item/:id', 'x-counter');
HomlyRouter.matchRoute('/item/:id', '/item/a')?.id.toUpperCase();
Homly.head({ title: 'Counter', jsonld: { count: 2 } });
const wasm = new ArrayBuffer(0);
const opts: RenderOptions = { seed: false, max_loop_items: 0 };
createRenderer(wasm).render('<p data-bind="title"></p>', { title: 'Hello' }, opts);
direct(wasm).render('<p>x</p>');
const error: Error = new RenderError('limited', 'limit_exceeded', 'max_loop_items');
void error;
