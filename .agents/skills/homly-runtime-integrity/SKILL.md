---
name: homly-runtime-integrity
description: Aplicar antes de cerrar cualquier cambio en homly-framework para asegurar seguridad CSP/XSS, rendimiento sin memory leaks y sincronización de artefactos distribuidos.
---

# Integridad del Runtime y Artefactos (homly-framework)

1. **Seguridad y CSP-1:** Prohibido usar `eval()`, `new Function()`, `innerHTML` sin escapar o `element.style.*` inline. Todo estilo interno debe pasar por `adoptedStyleSheets` (`@scope`) o `_BASE_CSS`. Verificar siempre `tests/dom/security.html` y `tests/dom/csp.html`.
2. **Gestión de Memoria:** Todo listener o efecto suscrito a un Signal debe limpiarse mediante `AbortSignal` o `WeakMap`/`WeakSet` al desconectar el Custom Element (`disconnectedCallback`), sin fugas al montar/desmontar listas dinámicas (`data-for`).
3. **Artefactos sincronizados:** Si se modificó `homly.js`, regenerar `homly.min.js`. Si cambió una API pública, comportamiento o código en `errors.json`, actualizar `README.md`, `llms.txt` y `llms-full.txt` en el mismo commit.
