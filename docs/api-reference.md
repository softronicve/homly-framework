# Referencia de API

## Directivas HTML

Las claves son literales y pertenecen al store. Usa una señal computada para formatear o derivar valores.

| Directiva | Comportamiento |
| --- | --- |
| `data-bind="clave"` | Reemplaza el contenido por texto escapado. `null` produce texto vacío. |
| `data-if="visible"` | Alterna `hidden` según la coerción booleana de JS. `"0"` y los arrays vacíos son truthy. |
| `data-bind-class="activo:visible, otra:clave"` | Alterna cada clase a partir de su señal. |
| `data-bind-attr="href:url, title:etiqueta"` | Enlaza pares separados por comas. El último `:` permite `xlink:href:url`. `null`, `""` y los valores bloqueados eliminan el atributo. Los booleanos aplican presencia, excepto `aria-*`, que recibe `"true"` o `"false"`. |
| `data-model="campo"` | Binding bidireccional de input, textarea y select. Admite checkbox booleano o grupos con arrays, radio, select múltiple e input numérico si la señal empezó como número. |
| `<template data-for="items" data-key="id">` | Usa el primer hijo elemento como fila. Exige un campo de identidad. Omite filas sin clave o con clave nula y conserva la primera identidad textual duplicada. Los campos de la fila prevalecen sobre los del padre. |
| `data-index="i"` | En un `template[data-for]`, registra la posición original desde cero y la actualiza al reconciliar. |
| `data-action="[evento[.tecla]->]nombre"` | Despacha un handler por nombre. Los eventos son `click`, `submit`, `change`, `input` y `keydown`. `guardar` equivale a `click->guardar`. `keydown.enter->guardar` filtra la tecla. |
| `data-action-default` | Permite el comportamiento por defecto del navegador en una acción interceptada. |
| `data-loading-text="Guardando…"` | Mientras se ejecuta una acción asíncrona, sustituye la etiqueta. Homly aplica `is-loading`, deshabilita botones o inputs y restaura sus hijos al terminar. |
| `data-router-link` | Marca enlaces que puede gestionar un `HomlyRouter` del mismo origen. |
| `data-homly-ssr` | Marca un host prerenderizado. El cliente adopta su contenido, incluso si está vacío. |
| `data-homly-state` | Marca el hijo directo `<script type="application/json">` que lee `Homly.initial`. |
| `data-homly-key` | Identifica filas SSR adyacentes al `template` para adoptarlas sin clonarlas. |

Una clave ausente conserva el contenido original. En los bindings de URL se aplica la [política por contexto](security.md#urls-y-atributos-dinámicos).

## Stores y señales

`Homly.createStore(initial)` devuelve `state` y `signals`. Cada señal tiene `get()`, `set(value)` y `subscribe(fn, signal?)`. La suscripción recibe el valor actual al registrarse. Usa un `AbortSignal` para liberar suscripciones. Actualiza listas y objetos con referencias nuevas.

- `Homly.computed(signals, fn, signal?, label?)` produce una señal de solo lectura.
- `store.computed(nombre, claves, fn)` registra la derivada en el store. Declara las dependencias explícitamente.
- `store.resource(nombre, claves, fetcher, opciones?)` registra `nombre`, `nombreLoading` y `nombreError`. El fetcher recibe los valores de las claves y un último argumento `{ signal }`. Su handle expone `refresh()`. `initial`, incluso `null`, siembra el valor y omite la primera carga. `debounce` agrupa cambios en milisegundos y `sync` inicia el refresco en el mismo tick. Cada carga cancela la anterior. Un error conserva el último valor correcto.
- `Homly.bindQuery(store, claves, signal?)` sincroniza señales con la query al cargar, navegar y usar el historial. Usa el valor inicial para inferir el tipo. Los arrays se codifican como parámetros repetidos y los valores por defecto se omiten de la URL.

~~~js
const store = Homly.createStore({ page: 1, query: '' });
const search = store.resource('results', ['page', 'query'], async (page, query, { signal }) => {
  const params = new URLSearchParams({ page: String(page), query });
  const response = await fetch('/api/search?' + params, { signal });
  if (!response.ok) throw new Error('HTTP ' + response.status);
  return response.json();
}, { debounce: 200 });
Homly.bindQuery(store, ['page', 'query']);
await search.refresh();
~~~

## HomlyComponent

Extiende `HomlyComponent` y regístralo con `customElements.define`. Usa `templateUrl` o `template`, que devuelve una función de HTML. `basePath` suele ser `import.meta.url`, y `styleUrl` o `styles` declaran CSS. Memoiza el getter `store`. `globalStores` añade bindings de stores compartidos. `actions` devuelve un mapa de handlers.

| Hook o propiedad | Uso |
| --- | --- |
| `onMount()` | Se ejecuta tras enlazar el HTML y el store. |
| `onActivate()` | Primera activación y reutilización por keep-alive. |
| `onDeactivate()` | El router ocultó una ruta keep-alive. |
| `onUnmount()` | Desmontaje real y cancelación de listeners. |
| `ready` y `signal` | Promesa de finalización de la hidratación y señal que aborta al desmontar. |
| `renderError(error)` | Personaliza la UI de fallo de carga. |

`connectedCallback()`, `connectedMoveCallback()` y `disconnectedCallback()` coordinan carga, movimientos y teardown. El navegador los invoca. `controller` es el controlador asociado a `signal`. La hidratación correcta emite `homly:hydrated`. Un handler recibe `(target, context)` con `event`, `host`, `signal` y, según corresponda, `item` o `formData`. Los fallos emiten `homly:action-error` con `detail: { name, error }`.

`Homly.initial(host, defaults)` superpone las claves del JSON de hidratación que ya existen en `defaults`. `Homly.bindView(container, store, signal?, ownRow?, fallback?)` y `Homly.bindList(container, store, signal?)` permiten enlazar DOM propio. `Homly.attachDispatcher(container, actions, context?)` registra la delegación de eventos.

## Router, metadatos y recursos

- `new HomlyRouter(rootId, { keepAlive })` enlaza un outlet ya existente. `add(path, tag, loader?)` registra rutas y opcionalmente un `import()`. `start()` resuelve la URL inicial. La ruta exacta gana sobre `:param` y cada parámetro se pasa como atributo. Define `/404` si quieres una vista de fallback.
- `navigate(to)` actualiza el historial y emite `homly:navigate`. `handleRoute(path)` resuelve el outlet. `HomlyRouter.matchRoute(pattern, path)` devuelve los parámetros o `null`.
- `prefetch(path)` adelanta el loader. Los enlaces del router precargan en hover o focus. `evict(path)` desaloja una ruta keep-alive, con teardown. El router expone `root`, `routes`, `keepAlive`, `alive`, `prefetched` y `current`.
- `Homly.head(tags)` escribe `title`, canonical, JSON-LD y metadatos. Los prefijos `og:`, `article:`, `product:`, `profile:` y `fb:` usan `property`. `null` o texto vacío quitan los metadatos, canonical y JSON-LD. Para `title`, `null` conserva el título y `""` lo vacía. Los scrapers necesitan esos valores en el HTML inicial.
- `Homly.loadTemplate(url)` carga HTML o CSS como texto. `templateCache` guarda las respuestas y `pendingRequests` colapsa peticiones simultáneas. `listItems` permite consultar el store de una fila.
- `Homly.messages.loadError` cambia el texto de error. `Homly.styleNonce` configura el nonce de la hoja de respaldo cuando el navegador carece de hojas construibles. [CSP estricta](security.md#csp-estricta)

## Diagnósticos

Activa `globalThis.HOM_DEBUG = true` o `?homly-debug` para diagnósticos. Configura `globalThis.HOM_DEBUG = 'verbose'` localmente si necesitas ver cambios de señales. Evita logs detallados en producción.

| Código | Significado |
| --- | --- |
| `H104` | Un ítem de lista es nulo, carece de clave o repite identidad. Se omite la fila. |
| `H105` | El `data-for` refiere a una señal ausente. |
| `H106` | El `template` tiene varios elementos raíz. Se monta el primero. |
| `H201` | Se escribió en una clave de store sin declarar. |
| `H202` | Un resource depende de una señal sin declarar. |
| `H301` | Falló el fetcher. El error se publica en `nombreError`. |
| `H401` | Se bloqueó el valor de un atributo dinámico. |
| `H501` | Una clave solicitada por `bindQuery` carece de señal. |
| `H601` | El getter `store` devuelve instancias distintas. |
| `H701` | Una ruta tiene un parámetro con mayúsculas. El atributo HTML se lee en minúsculas. |
| `H702` | Los parámetros del DOM prerenderizado difieren de la navegación. Se monta la ruta correspondiente. |

Consulta [`errors.json`](../errors.json) para el inventario de códigos y [`homly.d.ts`](../homly.d.ts) para las firmas TypeScript.
