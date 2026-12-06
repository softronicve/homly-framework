# Homly

Homly enlaza HTML declarado con señales y Web Components. El ESM del navegador funciona sin dependencias de runtime ni build. El SSR es opcional y entrega HTML que el mismo componente hidrata.

## Empieza aquí

- [Primer componente](docs/getting-started.md) con CDN `@v2.0.0`, Import Maps, SRI y TypeScript.
- [SSR e hidratación](docs/ssr.md) con PHP 8.4, PHP FFI, Node.js, Cloudflare Workers, Go y Python.
- [Seguridad](docs/security.md) para URLs, CSP, límites de renderizado y verificación de binarios.
- [Referencia](docs/api-reference.md) de directivas, ciclo de vida, store, router y códigos de diagnóstico.
- [Migration Guide y changelog](CHANGELOG.md#migration-guide-v1110--v200) para actualizar desde v1.11.0.

## Tamaño del cliente

Métricas del ESM del navegador con el build fijado en `package-lock.json`. El WASM y los wrappers se distribuyen por separado.

~~~text
homly.js: 1861 lines, 92532 bytes
homly.min.js: 15 lines, 23384 bytes
homly.min.js gzip -9: 9136 bytes
~~~

## Desarrollo

~~~sh
npm ci --ignore-scripts
npm run build
npm run size
npm test
npm run test:browser
php conformance/run.php
cargo test --locked
~~~

El [workflow de CI](.github/workflows/ci.yml) comprueba los artefactos, la documentación, los tipos y los bindings. [SPEC-012](docs/specs/SPEC-012-rust-universal-ssr.md) describe la arquitectura y la ABI. Este proyecto usa la [licencia MIT](LICENSE).
