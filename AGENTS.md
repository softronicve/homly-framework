# Reglas de homly-framework

## Seguridad

- Mantén el mismo contrato de URLs en `homly.js` y `renderers/homly.php`. Valida por contexto de atributo. En el portal, usa `safe_href()` para enlaces y `safe_src()` para recursos. Las portadas usan la política más restrictiva de `safe_media_url()`. Escapa la salida HTML después de validar.
- Conserva el aislamiento multi-tenant al renderizar e hidratar. Cada isla debe usar el estado del sitio resuelto para esa petición. El portal revalida la asignación, el estado y la versión antes de reutilizar la caché de un tenant.
- Las rutas con token, vista previa o colección, y las peticiones con credenciales, siempre requieren una respuesta privada y sin almacenamiento. Nunca emitas ni recomiendes `Cache-Control: public` para ellas.
- Respeta la CSP del consumidor y su política de framing. El portal usa `frame-ancestors 'none'` por defecto. Solo admite el origen exacto de homly-admin para las miniaturas autorizadas. Conserva la paridad de JS y PHP mediante fixtures de conformidad.

## Build y vendorización

- Usa Node 24, `npm ci --ignore-scripts` y `npm run build`. El build usa el esbuild fijado en `package-lock.json`. Mantén LF y genera `homly.min.js` a partir de `homly.js`.
- Si cambia un artefacto, copia los archivos completos a `myhomly.com/public/assets/vendor/homly.min.js` y `myhomly.com/src/vendor/homly.php`. Actualiza el SHA-256 y la versión correspondiente en cada `VENDOR.md`.
- Ejecuta `npm run verify:vendor` con el portal en el directorio hermano `myhomly.com`, o `npm run verify:vendor -- <ruta-del-portal>`. Registra la revisión publicada de origen en el `VENDOR.md` de los assets del portal. El CI del portal coteja las copias con esa revisión pública.
- Ejecuta `npm test` y `php conformance/run.php` con PHP 8.4 antes de publicar.
