# Reglas de homly-framework

## Modos de uso

- Conserva el CSR directo como ESM por CDN con tag fijo (`@v2.0.0`) sin compilación ni toolchain Rust. Usa el mismo tag del renderer y del ESM para hidratar las directivas nuevas. Mantén disponibles `homly.js`, `homly.min.js`, `renderers/homly.php` y `conformance/`.
- El SSR universal es opcional y vive en `crates/homly-ssr`. Comparte con PHP y JS los fixtures, las marcas de hidratación y la política de URL por contexto. Consulta [SPEC-012](docs/specs/SPEC-012-rust-universal-ssr.md) para las interfaces Rust, WASM y C-ABI.

## Seguridad

- Mantén el mismo contrato de URLs en `homly.js`, `renderers/homly.php` y `crates/homly-ssr`. Valida por contexto de atributo. En el portal, usa `safe_href()` para enlaces y `safe_src()` para recursos. Las portadas usan la política más restrictiva de `safe_media_url()`. Escapa la salida HTML después de validar.
- Usa el último `:` al interpretar un par de `data-bind-attr`. Conserva el namespace de `xlink:href` y el índice reactivo de `data-index` en CSR y al adoptar SSR. Añade casos compartidos para cambios en el protocolo.
- Conserva los límites de entrada y expansión de Rust. `renderers/homly-ffi.php` verifica `SHA256SUMS` antes de cargar un binario y propaga los errores del motor. En PHP-FPM reutiliza el scope de `ffi.preload` con una cabecera generada por `RenderFfi::preloadHeader()`. Conserva el fallback cuando no hay un binding disponible.
- Conserva el aislamiento multi-tenant al renderizar e hidratar. Cada isla debe usar el estado del sitio resuelto para esa petición. El portal revalida la asignación, el estado y la versión antes de reutilizar la caché de un tenant.
- En los bindings Go y Python, comparte el módulo WASM compilado y reserva una instancia exclusiva por llamada. Mantén las pruebas concurrentes de Go con `-race` y de Python sobre Wasmtime y la ABI nativa.
- Las rutas con token, vista previa o colección, y las peticiones con credenciales, siempre requieren una respuesta privada y sin almacenamiento. Nunca emitas ni recomiendes `Cache-Control: public` para ellas.
- Respeta la CSP del consumidor y su política de framing. El portal usa `frame-ancestors 'none'` por defecto. Solo admite el origen exacto de homly-admin para las miniaturas autorizadas. Conserva la paridad de JS y PHP mediante fixtures de conformidad.

## Build y vendorización

- Usa Node 24, `npm ci --ignore-scripts` y `npm run build`. El build usa el esbuild fijado en `package-lock.json`. Mantén LF y genera `homly.min.js` a partir de `homly.js`.
- Después de publicar la revisión del framework en `main`, si cambia un artefacto copia los archivos completos a `myhomly.com/public/assets/vendor/homly.min.js` y `myhomly.com/src/vendor/homly.php`. Si el portal habilita FFI, copia también `renderers/homly-ffi.php` a `myhomly.com/src/vendor/homly-ffi.php`. Actualiza el SHA-256 y la versión correspondiente en cada `VENDOR.md`.
- Ejecuta `npm run verify:vendor` con el portal en el directorio hermano `myhomly.com`, o `npm run verify:vendor -- <ruta-del-portal>`. Registra la revisión publicada de origen en el `VENDOR.md` de los assets del portal. El CI del portal coteja las copias con esa revisión pública.
- Ejecuta `npm audit` con las dependencias de desarrollo, `npm test`, `npm run size` y `php conformance/run.php` con PHP 8.4 antes de publicar. Mantén alineadas la versión npm, Cargo y el tag de release. El check de API coteja diagnósticos, declaraciones TypeScript, métricas y SRI.
- Si hay toolchain Rust, ejecuta `cargo test --locked`, `cargo fmt --all --check` y `cargo clippy --locked --all-targets -- -D warnings`. Compila el Wasm crudo y ejecuta `node crates/homly-ssr/tests/wasm-smoke.mjs`.
- Mantén `verify` como check requerido para `main` en GitHub. El job exige que pasen `web-php` y `rust`, incluidos los fixtures e integración FFI. El workflow de release usa `Cargo.lock` y adjunta `SHA256SUMS` al publicar un release con tag `v*`.
