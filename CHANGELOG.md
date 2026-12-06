# Changelog

## 2.0.0 · preparación de release

- Motor SSR universal en Rust con WASM para JS, Go y Python, y biblioteca nativa para PHP FFI. El renderer PHP independiente sigue disponible.
- Tipos del ESM y de los bindings, verificación de API y CI del protocolo. Los assets de release se generan desde el tag y se verifican con `SHA256SUMS`.
- Límites de plantilla, estado, profundidad, ítems y expansión. Fallar un límite produce un error tipado sin HTML parcial.
- Los bindings Go y Python reutilizan un módulo WASM compilado y asignan una instancia exclusiva a cada render concurrente.

### Migration Guide (v1.11.0 → v2.0.0)

| Comportamiento | Migración |
| --- | --- |
| Coerción PHP | `"0"`, arrays y objetos son truthy en `data-if` y `data-bind-class`. Pasa un booleano si la vista depende de la semántica anterior. Texto y atributos convierten números, arrays y objetos como JS. |
| Valores desactivados | Con clave presente, `null`, texto vacío, `false` fuera de ARIA o URL bloqueada quitan el atributo, aunque la plantilla trajera un valor. Una clase vinculada a falsy también se elimina. Pon el valor de reserva en el estado o quita el binding para conservar el atributo estático. Una clave ausente conserva el contenido original. |
| Identidad de lista | Se descartan claves ausentes o nulas y se conserva la primera fila por identidad textual. `1` y `"1"` representan la misma identidad. Usa un campo estable y único como `data-key`. `data-index` conserva la posición de origen y se actualiza al reordenar. |
| Atributos calificados | El último `:` separa el nombre y la clave en `data-bind-attr`. `xlink:href:url` escribe en el namespace XLink. Renombra las claves de estado con dos puntos usadas por esta directiva. |
| Entradas fuera de límites | Divide los renderizados grandes o controla `LimitExceeded`. Mantén los límites bajo control del servidor. |
| CSS | Se elimina `Homly.styleMode`. Borra las asignaciones a esa propiedad. Homly instala una hoja compartida por tag mediante `adoptedStyleSheets`. Configura `Homly.styleNonce` para autorizar el `<style>` compartido del fallback bajo CSP. |

Actualiza juntos el ESM, las plantillas hidratadas, el renderer y los tipos. Fija los imports CDN a `@v2.0.0` y recalcula SRI para el archivo elegido. Al vendorizar en otro repositorio copia los artefactos completos y actualiza sus hashes y revisión de origen. [Primeros pasos](docs/getting-started.md) · [Guía SSR](docs/ssr.md)

## 1.11.0

Validación contextual de URLs en JS y PHP, acotación de HTTP a entornos locales, build fijado y comprobaciones de los artefactos vendorizados. [Release](https://github.com/softronicve/homly-framework/releases/tag/v1.11.0)

## 1.10.0

Adopción de filas SSR, semilla de estado, renderer PHP 8.4, eventos delegados con modificadores y estilos por componente. [Implementación](https://github.com/softronicve/homly-framework/commit/bba17b6)

## 1.9.0

Rutas con parámetros, `store.resource`, filtros con `bindQuery`, acciones por fila, `Homly.head` y prefetch. [Release](https://github.com/softronicve/homly-framework/releases/tag/v1.9.0)

## 1.8.0–1.8.3

El router empezó a adoptar DOM prerenderizado. Los parches añadieron diagnósticos de listas y corrigieron la navegación entre anclas sin reiniciar el scroll. [Tags históricos](https://github.com/softronicve/homly-framework/tags)

## 1.1.0–1.7.0

El historial registra carga asíncrona de acciones en 1.2, keep-alive del router en 1.3, colapso de peticiones y error boundary en 1.4, señales computadas en 1.5, listas keyed en 1.6 y `HOM_DEBUG` en 1.7. [Tags históricos](https://github.com/softronicve/homly-framework/tags)
