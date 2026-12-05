# Seguridad

Las plantillas, los nombres de directivas, el binario y sus opciones proceden de la aplicación. Los valores del estado pueden venir de datos externos. Los renderers escapan texto y atributos y emiten la isla de hidratación como JSON inerte. Valida y limita las entradas en el servidor antes de construir el estado. Renderiza cada tenant con su propio estado y evita incluir credenciales o secretos en la isla.

## URLs y atributos dinámicos

| Contexto | Atributos | Admitidos |
| --- | --- | --- |
| Navegación | `href` y `xlink:href` | Rutas relativas, HTTPS, `mailto:` y `tel:` con contenido |
| Medios | `src` y `poster` | Rutas relativas, HTTPS y `data:image/` raster de tipo PNG, JPEG, GIF, WebP, AVIF, BMP o icono |
| Formularios | `action` y `formaction` | Rutas relativas y HTTPS |

El modo local explícito admite HTTP solo hacia loopback autorizado (`localhost`, `*.localhost`, `127.0.0.1` o `[::1]`). En CSR, Homly comprueba el host del documento. En Rust, activa `local: true` desde configuración del servidor. En PHP, habilita el entorno local solo en desarrollo mediante `HOMLY_ENV=local` o `MYHOMLY_ENV=local`.

Los bindings bloquean `on*`, `srcdoc`, esquemas ejecutables, referencias de red `//`, controles, barras invertidas, `file:` y `ftp:`. Se rechazan HTML y SVG en `data:`. Los filtros cubren las directivas Homly. Si la aplicación escribe URLs por su cuenta, valida para el contexto del destino antes de escapar el atributo. Inserta valores de usuario como texto y conserva plantillas de confianza.

## CSP estricta

Con `Homly.styleMode = null`, Homly usa `CSSStyleSheet` y `document.adoptedStyleSheets` cuando están disponibles. Sirve HTML, JS y CSS propios desde el mismo origen. Una política inicial para un sitio sin CDN puede ser:

~~~http
Content-Security-Policy: default-src 'self'; script-src 'self'; style-src 'self'; object-src 'none'; base-uri 'self'; frame-ancestors 'none'
~~~

Si usas un import map en línea, añade `nonce` en el HTML y su valor en `script-src`. Para el CDN autoriza su origen y conserva la integridad del módulo. Para navegadores sin hojas construibles, configura `Homly.styleNonce` antes de registrar los componentes y autoriza ese nonce en `style-src`. `styleMode = 'inline'` se conserva y usa un `<style>` por instancia con el mismo requisito de nonce. [Documentación de adoptedStyleSheets](https://developer.mozilla.org/en-US/docs/Web/API/Document/adoptedStyleSheets)

## Límites del servidor

| `RenderOptions` | Por defecto |
| --- | ---: |
| `max_template_bytes` | 262 144 bytes UTF-8 |
| `max_state_bytes` | 1 048 576 bytes UTF-8 |
| `max_loop_items` | 10 000 ítems acumulados en todos los bucles |
| `max_nesting_depth` | 64 niveles HTML o JSON |

El motor Rust impone además 8 MiB de trabajo de construcción y de HTML serializado, 100 000 nodos y atributos contabilizados, y 4 KiB de opciones JSON por ABI. Ante un exceso devuelve `LimitExceeded` y la ABI informa `error_code: "limit_exceeded"` y `limit`. Los wrappers JS, Go y Python permiten identificar esos campos. PHP 8.4 puro y FFI lanzan `Homly\LimitExceeded` con la propiedad `limit`. PHP usa límites fijos y mide el trabajo de expansión con su propio árbol.

Establece el tamaño máximo en el servidor HTTP antes de leer el cuerpo de la petición. Selecciona los límites en la aplicación. Conserva la separación de claves de caché y aplica `private, no-store` a respuestas con credenciales, tokens o vista previa.

## Verifica los artefactos

Descarga `SHA256SUMS` y los archivos de la misma [release](https://github.com/softronicve/homly-framework/releases) por un canal de confianza. En un directorio con todos los archivos de ese manifiesto ejecuta:

~~~sh
sha256sum -c SHA256SUMS
~~~

Si descargaste solo un binario, compara la entrada exacta de su nombre con `sha256sum homly-ssr-x86_64-unknown-linux-gnu.so` o `Get-FileHash -Algorithm SHA256` en PowerShell. Hazlo antes de instanciar el WASM o cargar la biblioteca. PHP FFI comprueba el hash del binario antes de generar la cabecera persistente o cargar por CLI. Instala la biblioteca, el manifiesto y la cabecera fuera del alcance de escritura del worker.
