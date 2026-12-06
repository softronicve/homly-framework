# Primer componente sin build

Guarda el ejemplo como `index.html` y sírvelo con `python -m http.server 8000`. Abre `http://localhost:8000`. El navegador descarga el ESM fijado a `@v2.0.0` y actualiza el botón mediante el store.

~~~html
<!doctype html>
<html lang="es">
<meta charset="utf-8">
<title>Contador</title>
<link rel="modulepreload" crossorigin="anonymous"
      href="https://cdn.jsdelivr.net/gh/softronicve/homly-framework@v2.0.0/homly.min.js"
      integrity="sha384-TXQXn7E5eQx0JvmJOY6kyWpNmL+pill19ciaK90xyUIWIKcGxrLSLkvU18aL7M12">
<script type="importmap">
{
  "imports": {
    "homly": "https://cdn.jsdelivr.net/gh/softronicve/homly-framework@v2.0.0/homly.min.js"
  },
  "integrity": {
    "https://cdn.jsdelivr.net/gh/softronicve/homly-framework@v2.0.0/homly.min.js": "sha384-TXQXn7E5eQx0JvmJOY6kyWpNmL+pill19ciaK90xyUIWIKcGxrLSLkvU18aL7M12"
  }
}
</script>
<demo-counter></demo-counter>
<script type="module">
  import { Homly, HomlyComponent } from 'homly';

  class Counter extends HomlyComponent {
    #store = Homly.createStore({ count: 0 });
    get store() { return this.#store; }
    get template() { return () => '<button data-action="next" data-bind="count"></button>'; }
    get actions() {
      return { next: () => { this.store.state.count += 1; } };
    }
  }
  customElements.define('demo-counter', Counter);
</script>
</html>
~~~

El atributo `integrity` del preload y la entrada `integrity` del import map se calculan sobre los bytes exactos de `homly.min.js`. Actualiza el URL y el hash juntos al cambiar de versión. Comprueba el soporte de integridad de import maps en tus navegadores objetivo. Para la variante sin minificar, usa el digest correspondiente a `homly.js`. [Modelo de integridad de import maps](https://html.spec.whatwg.org/multipage/webappapis.html#import-map-integrity)

~~~sh
openssl dgst -sha384 -binary homly.min.js | openssl base64 -A
~~~

## Tipos en el editor

Descarga [`homly.d.ts`](../homly.d.ts) del mismo tag a `types/homly.d.ts`. En un proyecto JavaScript añade `jsconfig.json` para comprobar los tipos manteniendo el mismo import map en el navegador.

~~~json
{
  "compilerOptions": {
    "target": "ES2022",
    "module": "ESNext",
    "moduleResolution": "bundler",
    "checkJs": true,
    "noEmit": true,
    "paths": { "homly": ["./types/homly.d.ts"] }
  }
}
~~~

Para aplicar la comprobación, mueve el módulo en línea a `app.js` y cárgalo con `<script type="module" src="./app.js"></script>`. En un proyecto que instala el paquete, la entrada `homly-framework` resuelve `homly.d.ts` automáticamente. El helper de servidor tiene sus propios tipos en `homly-framework/ssr`.

Si el sitio usa CSP estricta, añade el nonce de la respuesta al import map y al script en línea o usa el módulo externo. Consulta [seguridad](security.md) y [referencia](api-reference.md) para preparar la aplicación.
