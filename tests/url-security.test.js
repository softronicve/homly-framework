// Validación de URLs por contexto en Homly._attrAllowed (SPEC-011 P1.2).
// Corre sin DOM ni build: node tests/url-security.test.js

import assert from 'node:assert/strict';

globalThis.HTMLElement ??= class {};
const { Homly } = await import('../homly.js');

let passed = 0;
function check(name, actual, expected) {
  assert.strictEqual(actual, expected, name);
  passed++;
}

const PROD = 'https://myhomly.com/';
const LOCAL = 'http://127.0.0.1:8290/';

// 1. Esquemas peligrosos y atributos bloqueados en cualquier contexto
for (const bad of [
  'javascript:alert(1)',
  'JavaScript:alert(1)',
  "java\tscript:alert(1)",
  "java\nscript:alert(1)",
  'vbscript:msgbox(1)',
  'data:text/html,<script>alert(1)</script>',
  'data:image/svg+xml,<svg onload=alert(1)>',
  'file:///etc/passwd',
  'ftp://cdn.example/a.jpg',
  '//evil.example/phish',
  'https:evil.example/sin-barras',
]) {
  check(`href bloquea ${bad}`, Homly._attrAllowed('href', bad, PROD), false);
  check(`src bloquea ${bad}`, Homly._attrAllowed('src', bad, PROD), false);
}
check('on* bloqueado (minúsculas)', Homly._attrAllowed('onclick', 'alert(1)', PROD), false);
check('on* bloqueado (mayúsculas)', Homly._attrAllowed('ONLOAD', 'alert(1)', PROD), false);
check('srcdoc bloqueado', Homly._attrAllowed('srcdoc', '<p>x</p>', PROD), false);

// 2. Separación por contexto: href vs src vs action
check('mailto: permitido en href', Homly._attrAllowed('href', 'mailto:hola@myhomly.com', PROD), true);
check('tel: permitido en href', Homly._attrAllowed('href', 'tel:+584141234567', PROD), true);
check('mailto: bloqueado en src', Homly._attrAllowed('src', 'mailto:hola@myhomly.com', PROD), false);
check('tel: bloqueado en src', Homly._attrAllowed('src', 'tel:+584141234567', PROD), false);
check('mailto: bloqueado en action', Homly._attrAllowed('action', 'mailto:hola@myhomly.com', PROD), false);
check('data:image/png permitido en src', Homly._attrAllowed('src', 'data:image/png;base64,AAAA', PROD), true);
check('data:image/gif permitido en src', Homly._attrAllowed('src', 'data:image/gif;base64,R0lGODlh', PROD), true);
check('data:image/png bloqueado en href', Homly._attrAllowed('href', 'data:image/png;base64,AAAA', PROD), false);
check('data:image/png bloqueado en action', Homly._attrAllowed('action', 'data:image/png;base64,AAAA', PROD), false);

// 3. Plaintext http:// bloqueado fuera de entorno local
check('http:// externo bloqueado en href (prod)', Homly._attrAllowed('href', 'http://cdn.example/casa', PROD), false);
check('http:// externo bloqueado en src (prod)', Homly._attrAllowed('src', 'http://cdn.example/foto.webp', PROD), false);
check('http:// externo bloqueado en href (local)', Homly._attrAllowed('href', 'http://cdn.example/casa', LOCAL), false);
check('http:// externo bloqueado en src (local)', Homly._attrAllowed('src', 'http://cdn.example/foto.webp', LOCAL), false);
check('http:// localhost bloqueado en producción', Homly._attrAllowed('src', 'http://127.0.0.1:8190/foto.webp', PROD), false);
check('http:// localhost permitido en entorno local', Homly._attrAllowed('src', 'http://127.0.0.1:8190/foto.webp', LOCAL), true);
check('http:// *.localhost permitido en entorno local', Homly._attrAllowed('href', 'http://api.localhost:8190/x', LOCAL), true);

// 4. URLs seguras
check('https:// permitido en href', Homly._attrAllowed('href', 'https://myhomly.com/inmueble/1', PROD), true);
check('https:// permitido en src', Homly._attrAllowed('src', 'https://cdn.myhomly.com/foto.webp', PROD), true);
check('ruta relativa / permitida en href', Homly._attrAllowed('href', '/inmueble/1', PROD), true);
check('ruta relativa sin barra permitida en src', Homly._attrAllowed('src', 'img/foto.webp', PROD), true);
check('fragmento # permitido en href', Homly._attrAllowed('href', '#contactar', PROD), true);
check('atributo no URL sin restricción', Homly._attrAllowed('data-info', 'javascript:texto', PROD), true);

console.log(`✓ url-security: ${passed} checks OK`);
