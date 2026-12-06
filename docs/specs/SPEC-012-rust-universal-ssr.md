# SPEC-012 · Motor SSR universal en Rust · v2.0.0

Base de interoperabilidad: [Homly v1.11.0](https://github.com/softronicve/homly-framework/releases/tag/v1.11.0). Alcance: motor SSR, hidratación compatible, límites de renderizado y distribución de sus interfaces binarias.

## Arquitectura y modos

- **CSR directo.** Carga `homly.js` o `homly.min.js` como ESM por CDN con el tag fijo `@v2.0.0`. Para hidratar las nuevas directivas usa el ESM del mismo tag que el renderer. El navegador carga las plantillas, enlaza el store y ejecuta el ciclo de vida. Este modo funciona sin build, Rust, WASM ni FFI.
- **SSR opcional.** El servidor pasa el HTML interior de un componente y el estado JSON de la petición a `crates/homly-ssr`. Inserta el resultado en un host con `data-homly-ssr`. El mismo ESM hidrata los nodos existentes. `renderers/homly.php` también está disponible como renderer PHP 8.4 independiente.
- El workspace Cargo contiene un crate con un núcleo común para `rlib`, `cdylib` nativo y `cdylib` Wasm. `dom_query` y `html5ever` analizan fragmentos y conservan el contenido inerte de `template`. `serde` y `serde_json` manejan JSON, `url` valida autoridades con el estándar WHATWG y `ryu-js` convierte números como ECMAScript. `wasm-bindgen` es opcional. El motor opera en memoria y carece de dependencias nativas de terceros.

## Contrato declarativo

| Superficie | Render en servidor e hidratación |
| --- | --- |
| `data-bind="clave"` | Clave literal del store. Una ausente deja el texto original, `null` produce texto vacío y los demás valores siguen la conversión de texto de JavaScript. El contenido reemplaza los hijos como texto HTML escapado. |
| `data-if="clave"` | Con clave presente, agrega `hidden=""` para un valor falsy o quita `hidden` para un valor truthy. Una clave ausente deja el atributo original. |
| `data-bind-class="clase:clave, otra:otraClave"` | Activa o desactiva cada token en orden según el valor de la clave. |
| `data-bind-attr="atributo:clave, otro:otraClave"` | Clave ausente conserva el atributo original. `null`, cadena vacía, `false` fuera de ARIA y valores bloqueados lo quitan. `true` fuera de ARIA escribe una cadena vacía si la política lo permite. `aria-*` usa las cadenas `true` y `false`. El último `:` separa atributo y clave. Se admiten espacios alrededor del separador y se ignoran pares incompletos. `xlink:href:clave` usa el namespace XLink en SVG, tanto al escribir como al eliminar un vínculo bloqueado o vacío. |
| `template[data-for][data-key]` | Genera filas de un array en orden, inmediatamente después de su plantilla. Requiere un `data-key` no vacío aunque falte el array. Usa el primer hijo elemento de `template.content` y lo marca con `data-homly-key`. Admite ítems objeto y arrays con claves de índice canónicas. Omite ítems sin clave, claves nulas y duplicados de la identidad serializada. Cada bucle anidado lee el array de su propio ítem. Los escalares de la fila pueden consultar el ámbito padre inmediato. |
| `data-index="clave"` | Rust y PHP prerenderizan la posición original de la fila en el array, empezando en cero. El cliente crea la misma señal al adoptar SSR o clonar en CSR y la actualiza al reordenar. El índice tiene precedencia sobre un campo homónimo en la fila. El estado de hidratación conserva los ítems originales. |
| `data-model` | El cliente enlaza input, textarea, radio, checkbox simple o de grupo, select simple o múltiple y entradas numéricas o de rango cuyo valor inicial es numérico. Rust conserva la directiva para la hidratación. |
| `data-action`, `data-action-default`, `data-router-link`, `data-loading-text` | El cliente registra eventos, navegación y estados de carga. Rust conserva sus marcas. |
| `data-homly-state`, `data-homly-key`, `data-homly-ssr` | Isla de hidratación, identidad de fila y marca del host. La aplicación crea el host. Un host descendiente marcado delimita un componente renderizado con su propio estado. |
| `data-homly-head`, `data-homly-scope`, `data-homly-error` | Marcas del cliente para metadatos, estilos y errores. |
| Expresiones y formateadores | Las directivas resuelven claves literales. Las rutas anidadas, operaciones, interpolaciones y pipes carecen de gramática propia. Formatea en el servidor o usa señales derivadas mediante `store.computed` en el cliente. El formateador de diagnóstico se usa en logs. |

Los 30 `expected.html` compartidos se comprueban byte a byte en PHP y Rust, y se hidratan en las pruebas de navegador. Los tres renderers tratan `"0"`, arrays y objetos como truthy, quitan las clases y atributos desactivados y conservan la primera fila de cada identidad textual. Una clave nula o ausente omite la fila. El índice sigue siendo la posición en el array original. Los valores de texto y atributo normalizan NUL a U+FFFD para conservar el mismo DOM al hidratar.

Por defecto se antepone un `<script type="application/json" data-homly-state="">` con el estado. Se escapan `<`, `>`, `&`, `/`, U+2028 y U+2029 en el JSON. El objeto raíz vacío usa el `[]` de PHP. `Homly.initial` superpone los valores sobre las claves declaradas por el consumidor. `seed: false` emite el fragmento para usarlo bajo una isla existente.

## Seguridad

El HTML es una plantilla de la aplicación. El estado puede contener valores externos. El serializador HTML5 escapa el texto y entrecomilla y escapa los atributos. Un `data-bind` con clave presente en un elemento de texto crudo o ejecutable (`script`, `style`, `xmp`, `iframe`, `noembed`, `noframes`, `noscript`, `plaintext`) produce un error de plantilla. El consumidor controla los contextos de interpretación adicionales que introduce su plantilla, como CSS o metadatos.

Se bloquean nombres de atributo inválidos, `on*` y `srcdoc` sin distinguir mayúsculas. Se rechazan URL con C0 y DEL, valores vacíos, referencias de red `//`, barras invertidas y esquemas fuera de la tabla. La validación precede al escape. Una ruta relativa puede incluir dos puntos después del primer `/`, `?` o `#`.

| Atributos | Valores permitidos |
| --- | --- |
| `href`, `xlink:href` | Rutas relativas, `https://`, `mailto:` o `tel:` con contenido. |
| `src`, `poster` | Rutas relativas, `https://` y `data:image/` de subtipo `png`, `jpg`, `jpeg`, `gif`, `webp`, `avif`, `bmp` o `x-icon` seguido de `;`. |
| `action`, `formaction` | Rutas relativas y `https://`. |

Los seis atributos admiten `http://` únicamente con `local: true` y destino `localhost`, `*.localhost`, `127.0.0.1` o `[::1]`. Esta opción la fija el servidor. PHP obtiene el modo local del entorno y JS lo obtiene del host de `document.baseURI`. HTTP(S) requiere autoridad explícita válida. El servidor elige los datos de la petición que pueden aparecer en el HTML y la semilla pública.

## API Rust y errores

~~~rust
pub fn render_template(
    template: &str,
    state_json: &str,
    options: RenderOptions,
) -> Result<String, RenderError>;
~~~

El estado raíz es un objeto JSON UTF-8. Las opciones de los adaptadores son un objeto JSON UTF-8 con campos booleanos opcionales `seed` (predeterminado `true`) y `local` (predeterminado `false`). Usa `{}` para los valores predeterminados. JSON inválido, tipos incorrectos, campos de opción desconocidos y plantillas inválidas producen errores descriptivos. Los campos numéricos de la tabla se aceptan como enteros no negativos. El nombre del límite en `RenderError::LimitExceeded` identifica la comprobación que se agotó. Las opciones las fija la aplicación.

| Opción | Predeterminado | Alcance |
| --- | ---: | --- |
| `max_template_bytes` | 262 144 | Bytes UTF-8 del HTML antes de analizarlo. |
| `max_state_bytes` | 1 048 576 | Bytes UTF-8 del estado antes de analizar el JSON. |
| `max_loop_items` | 10 000 | Total de ítems considerados por todos los bucles, incluido cada bucle anidado y los ítems omitidos. |
| `max_nesting_depth` | 64 | Profundidad de elementos del HTML, incluyendo contenido de `template`, y de contenedores JSON contando el objeto raíz. El máximo efectivo es 127. |

El render también tiene topes fijos de 8 MiB para el trabajo de construcción acumulado y el HTML serializado, 100 000 nodos y atributos contabilizados durante el render, y 4 KiB para las opciones JSON de la ABI y WASM. Se contabilizan las copias antes de clonar y los valores antes de escribirlos. Un error devuelve solo el error, sin HTML parcial. Comprueba el tamaño de la entrada en el host antes de copiarla a la memoria lineal o serializarla desde PHP.

## ABI nativa

~~~c
char *homly_ssr_render(const char *template_ptr, const char *state_json_ptr, const char *options_json_ptr);
void homly_ssr_free_string(char *ptr);
~~~

Las entradas son cadenas UTF-8 terminadas en NUL, prestadas durante la llamada. La respuesta contiene `{"ok":true,"html":"..."}` o `{"ok":false,"error":"..."}` como cadena UTF-8 terminada en NUL. Entradas nulas o UTF-8 inválido devuelven un error JSON. El consumidor lee o copia el contenido y llama exactamente una vez a `homly_ssr_free_string`. Pasar `NULL` a esta última es seguro. El host garantiza la validez de punteros no nulos y permite que la biblioteca libere la memoria que asignó. Cada llamada tiene estado independiente. Los errores de límites incluyen `"error_code":"limit_exceeded"` y `"limit":"max_template_bytes"` (o el límite alcanzado) además del mensaje `error`.

`cargo build --locked --release` produce `homly_ssr.dll` en Windows, `libhomly_ssr.so` en Linux y `libhomly_ssr.dylib` en macOS. Go con cgo, Python con ctypes y servidores nativos pueden usar la misma ABI.

### PHP 8.4 con FFI

Carga [`renderers/homly-ffi.php`](../../renderers/homly-ffi.php) en el servidor e indica el binario correspondiente al sistema y arquitectura. El adaptador verifica el archivo local contra el `SHA256SUMS` publicado junto al binario. Los dos archivos deben proceder del mismo release y vivir en un directorio de solo lectura para el proceso PHP.

~~~php
require_once '/srv/homly/renderers/homly-ffi.php';

$renderer = new \Homly\RenderFfi('/srv/homly/bin/homly-ssr-x86_64-unknown-linux-gnu.so');
echo $renderer->template($html, ['titulo' => 'Casas en Barquisimeto']);
~~~

El constructor acepta una ruta de manifiesto opcional. El caché estático reutiliza el binding verificado dentro de una petición. Para PHP-FPM en Unix, genera la cabecera como parte del despliegue, antes de arrancar FPM:

~~~php
require_once '/srv/homly/renderers/homly-ffi.php';
echo \Homly\RenderFfi::preloadHeader('/srv/homly/bin/homly-ssr-x86_64-unknown-linux-gnu.so');
~~~

`preloadHeader()` verifica el manifiesto. Guarda la salida en un archivo de solo lectura para los workers y configura `ffi.preload=/srv/homly/bin/homly-ffi.h`. En un pool de código de confianza, habilita `ffi.enable=true` para que `FFI::scope()` esté disponible durante la petición. PHP registra el scope al iniciar FPM. Construye `RenderFfi` con las mismas rutas que usaste al generar la cabecera. Las peticiones recuperan el scope persistente sin volver a abrir el binario ni el manifiesto. Reinicia FPM al cambiar de release. Para CLI o uso sin precarga, `FFI::cdef` puede cargar una biblioteca verificada cuando la configuración lo permite. [Configuración FFI](https://www.php.net/ffi.configuration.php) · [Scopes FFI](https://www.php.net/manual/en/ffi.scope.php)

Con FFI deshabilitado, el binario ausente o FPM sin un scope accesible, el adaptador delega en `Homly\Render`. Ambos motores aplican límites de entrada, listas y expansión. Los parsers HTML5 y el cálculo del trabajo de expansión son propios de cada motor. Un manifiesto ausente o inválido para un binario presente durante la carga, un hash incorrecto y los errores del motor se propagan.

En `myhomly.com`, `src/vendor/homly-ffi.php` es opcional. Si se copia, registra su SHA-256 y usa el mismo commit publicado que para las copias de JS y PHP. `npm run verify:vendor -- <ruta-del-portal>` coteja todas las copias presentes. `scripts/verify-portal.php` verifica los hashes y ejecuta el adaptador con FFI deshabilitado.

## Wasm `wasm32-unknown-unknown`

La [guía SSR](../ssr.md) muestra el uso de los wrappers oficiales en JS, Go y Python. Todos consumen el binario crudo y gestionan la memoria por el usuario. La ABI y los bindings generados que se detallan aquí también sirven a integradores de bajo nivel.

Go y Python comparten el módulo compilado y prestan una memoria lineal exclusiva a cada render. Admiten hasta 32 y 16 llamadas simultáneas, respectivamente. Cada pool conserva hasta ocho instancias inactivas y descarta las que superan 8 MiB de memoria o devuelven un error del motor.

~~~sh
rustup target add wasm32-unknown-unknown
cargo build --locked --release --target wasm32-unknown-unknown
node crates/homly-ssr/tests/wasm-smoke.mjs
cargo build --locked --release --target wasm32-unknown-unknown --features wasm --target-dir target/wasm-js
wasm-bindgen --target web --out-dir target/wasm-js/web target/wasm-js/wasm32-unknown-unknown/release/homly_ssr.wasm
wasm-bindgen --target nodejs --out-dir target/wasm-js/node target/wasm-js/wasm32-unknown-unknown/release/homly_ssr.wasm
printf '%s\n' '{"type":"commonjs"}' > target/wasm-js/node/package.json
~~~

Instala una versión de `wasm-bindgen-cli` que coincida con `wasm-bindgen` en `Cargo.lock`. El módulo JavaScript expone `render(template, state_json, options_json)` y devuelve el HTML. Los errores se lanzan como un mensaje JavaScript a través de `Result<String, JsValue>`.

- **Node.js** carga el módulo generado con `--target nodejs`. **Deno y Bun** usan el ESM `--target web`, inicializado con los bytes del binario o un `WebAssembly.Module`.
- **Cloudflare Workers** importa `homly_ssr_bg.wasm` como `WebAssembly.Module` e inicializa el ESM con `initSync({ module })`.
- **Go wazero y Python wasmtime** instancian el módulo crudo `target/wasm32-unknown-unknown/release/homly_ssr.wasm` sin imports ni glue JS. El host llama `homly_ssr_alloc(len: u32) -> u32` para cada entrada, escribe UTF-8 más NUL en `memory` y llama `homly_ssr_render` con los tres offsets. Lee la respuesta hasta NUL en la memoria actual y llama `homly_ssr_free_string`. Libera cada entrada con `homly_ssr_free_buffer(ptr: u32, len: u32)` usando la longitud exacta de la reserva. `alloc` devuelve cero para longitud cero o si falla la reserva. Liberar el offset cero es seguro. El host vuelve a obtener la vista de memoria después de llamadas que puedan ampliarla.

Referencias: [destino Rust](https://doc.rust-lang.org/rustc/platform-support/wasm32-unknown-unknown.html), [despliegue wasm-bindgen](https://wasm-bindgen.github.io/wasm-bindgen/reference/deployment.html), [Wasm en Cloudflare Workers](https://developers.cloudflare.com/workers/runtime-apis/webassembly/).

## Distribución y aceptación

Al publicar en [GitHub Releases](https://github.com/softronicve/homly-framework/releases) un release con un tag `v*`, [Release SSR](../../.github/workflows/release-ssr.yml) compila el commit del tag con `Cargo.lock`, ejecuta pruebas y adjunta estos archivos:

- Bibliotecas con triple de destino en el nombre para Linux GNU x86_64 y arm64, macOS x86_64 y arm64, y Windows MSVC x86_64.
- `homly-ssr-wasm32-unknown-unknown.tar.gz`, con el Wasm crudo en `raw/`, CommonJS en `nodejs/`, ESM en `web/` y los wrappers oficiales en `bindings/js/` y `bindings/python/`. El paquete Go se instala desde el módulo `github.com/softronicve/homly-framework/v2`.
- `SHA256SUMS` con una entrada para cada biblioteca y para el paquete Wasm.

El repositorio debe permitir que el workflow adjunte assets a un release publicado. Conserva el nombre de la biblioteca descargada para que coincida con el manifiesto.

~~~sh
sha256sum -c SHA256SUMS
~~~

En PowerShell, `Get-FileHash -Algorithm SHA256 ./homly-ssr-x86_64-pc-windows-msvc.dll` devuelve el hash que se compara con la entrada correspondiente del manifiesto.

El check `verify` de [CI](../../.github/workflows/ci.yml) exige que pasen tanto `web-php` como `rust`. La regla de repositorio [Homly CI](https://github.com/softronicve/homly-framework/rules/28795842) exige `verify` de GitHub Actions para `main`. CI verifica el artefacto minificado, el navegador, PHP 8.4 con y sin FFI, los 30 fixtures compartidos, formato y Clippy, las pruebas Rust (incluidas las entradas generadas reproducibles de `tests/adversarial.rs`), el Wasm crudo y la compilación con bindings. [Reglas de checks requeridos de GitHub](https://docs.github.com/en/repositories/configuring-branches-and-merges-in-your-repository/managing-rulesets/available-rules-for-rulesets#require-status-checks-to-pass-before-merging)
