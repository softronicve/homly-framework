---
name: homly-isomorphic-parity
description: Aplicar siempre al modificar directivas, expresiones, hidratación o renderizado en homly.js, renderers/homly.php o cualquier renderer SSR en otro lenguaje (Python, Node, Rust, Go).
---

# Paridad Isomórfica Multi-Lenguaje (homly-framework)

`homly-framework` separa el runtime cliente (`homly.js`, zero-build) del renderizado SSR en servidor mediante una **especificación declarativa única** validada por `conformance/fixtures/`.

1. **Los Fixtures son la Ley:** Ninguna directiva (`data-bind`, `data-if`, `data-for`, atributos dinámicos, sanitización de URLs o formateo) puede existir solo en `homly.js` sin estar definida en `conformance/fixtures/<caso>/` (`template.html`, `state.json`, `expected.html`) y registrada en `conformance/fixtures/index.json`.
2. **Paridad Obligatoria entre Runtimes:**
   - Todo cambio en el lenguaje de plantillas debe actualizar simultáneamente `homly.js` y los renderers oficiales activos (`renderers/homly.php`, y futuros `renderers/homly.py`, `renderers/homly.js`, etc.).
   - Cualquier nuevo renderer en otro lenguaje (Python, Node, Rust) se considera válido **únicamente** cuando pasa el 100% de los casos de `conformance/fixtures/index.json` sin modificar los archivos `.html` o `.json` de los fixtures.
3. **Cero Dependencias de Runtime:** Todo renderer oficial (`homly.php`, `homly.py`, etc.) debe implementarse usando únicamente la biblioteca estándar del lenguaje (ej. `DOMDocument` en PHP, `html.parser`/`xml` en Python) sin exigir frameworks externos.
4. **Verificación Cruzada:** Al tocar el motor, ejecutar siempre `php conformance/run.php` y `node tests/run-browser.mjs` en la misma tarea.
