# Renderizado e hidratación SSR

Usa CSR para vistas donde los datos se cargan en el navegador. Usa SSR cuando necesitas contenido inicial para el primer paint, HTML indexable o un prerender que reutilice el resultado del servidor. En ambos casos el navegador ejecuta los mismos Web Components.

## Protocolo

Renderiza el HTML interior de cada componente y envuélvelo en su etiqueta con `data-homly-ssr`. El renderer emite `<script type="application/json" data-homly-state="">` como hijo directo del host. `Homly.initial` lee esa isla y superpone las claves declaradas. Las filas con `data-homly-key` se adoptan en su sitio. Usa `seed: false` (Rust y los wrappers) o `fragment()` (PHP) para contenido bajo una isla ya existente. Para recursos asíncronos pasa el valor precargado a `store.resource(..., { initial })`.

Guarda este cliente como `public/card.js` para cualquiera de los ejemplos. Sirve las rutas `/` y `/card.js` desde el mismo sitio. Si usas SRI o CSP, aplica la configuración de [primeros pasos](getting-started.md) y [seguridad](security.md).

~~~js
import { Homly, HomlyComponent } from 'https://cdn.jsdelivr.net/gh/softronicve/homly-framework@v2.0.0/homly.min.js';

class ListingCard extends HomlyComponent {
  #store;
  get store() {
    return this.#store ??= Homly.createStore(Homly.initial(this, { title: '' }));
  }
}
customElements.define('listing-card', ListingCard);
~~~

## PHP 8.4 puro

Coloca `renderers/homly.php` fuera del directorio público. Guarda este archivo como `public/index.php`. En desarrollo ejecuta `php -S 127.0.0.1:8080 -t public`.

~~~php
<?php
require_once __DIR__.'/../renderers/homly.php';

header('Content-Type: text/html; charset=UTF-8');
$html = Homly\Render::template('<h1 data-bind="title"></h1>', ['title' => 'Casa Ávila']);
echo '<!doctype html><meta charset="utf-8"><title>Ficha</title>'
    .'<listing-card data-homly-ssr>'.$html.'</listing-card>'
    .'<script type="module" src="/card.js"></script>';
~~~

## PHP 8.4 FFI en PHP-FPM

Instala `renderers/homly.php` y `renderers/homly-ffi.php` juntos. Coloca el binario y el `SHA256SUMS` de su release en un directorio administrado por el despliegue. Guarda este archivo como `/srv/listing/config.php` y ajusta la plataforma si corresponde.

~~~php
<?php
require_once __DIR__.'/renderers/homly-ffi.php';
const HOMLY_LIBRARY = '/srv/listing/bin/homly-ssr-x86_64-unknown-linux-gnu.so';
~~~

Genera la cabecera verificada antes de arrancar PHP-FPM. Escribe la cabecera en un directorio de solo lectura para los workers.

~~~sh
cd /srv/listing
php -r 'require "config.php"; echo Homly\RenderFfi::preloadHeader(HOMLY_LIBRARY);' > bin/homly-ffi.h
~~~

Configura un pool que ejecute código de confianza con `ffi.enable=true`, y carga la cabecera con `ffi.preload=/srv/listing/bin/homly-ffi.h` en configuración de arranque de FPM. Reinícialo al cambiar de release. El adaptador usa el scope de FPM cuando está disponible. Si FFI está deshabilitado o falta la biblioteca, usa PHP. [Scopes persistentes de FFI](https://www.php.net/manual/en/ffi.scope.php)

~~~php
<?php
require_once __DIR__.'/../config.php';

$renderer = new Homly\RenderFfi(HOMLY_LIBRARY);
header('Content-Type: text/html; charset=UTF-8');
$html = $renderer->template('<h1 data-bind="title"></h1>', ['title' => 'Casa Ávila']);
echo '<!doctype html><meta charset="utf-8"><title>Ficha</title>'
    .'<listing-card data-homly-ssr>'.$html.'</listing-card>'
    .'<script type="module" src="/card.js"></script>';
~~~

## Node.js

Descarga el paquete WASM de la [release v2.0.0](https://github.com/softronicve/homly-framework/releases/tag/v2.0.0), verifica `SHA256SUMS` y descomprímelo. Guarda `server.mjs` junto a `raw/` y `bindings/` y ejecuta `node server.mjs`.

~~~js
import { createServer } from 'node:http';
import { readFileSync } from 'node:fs';
import { createRenderer } from './bindings/js/index.mjs';

const engine = createRenderer(readFileSync(new URL('./raw/homly_ssr.wasm', import.meta.url)));
const client = readFileSync(new URL('./public/card.js', import.meta.url));
createServer((req, res) => {
  if (req.url === '/card.js') {
    res.writeHead(200, { 'Content-Type': 'text/javascript; charset=UTF-8' }).end(client);
    return;
  }
  if (req.url !== '/') { res.writeHead(404).end(); return; }
  const html = engine.render('<h1 data-bind="title"></h1>', { title: 'Casa Ávila' });
  res.writeHead(200, { 'Content-Type': 'text/html; charset=UTF-8' }).end(
    '<!doctype html><meta charset="utf-8"><title>Ficha</title>'
    + '<listing-card data-homly-ssr>' + html + '</listing-card>'
    + '<script type="module" src="/card.js"></script>',
  );
}).listen(8080, '127.0.0.1');
~~~

En Deno puedes cargar los bytes con `await Deno.readFile(...)` y permiso de lectura. En Bun puedes usar `await Bun.file(...).arrayBuffer()`. El mismo `createRenderer` acepta los bytes o un `WebAssembly.Module`.

## Cloudflare Workers

Usa la misma estructura extraída. Guarda `worker.mjs` junto al binario en `raw/` y conserva `public/card.js`. Workers importa el binario como un módulo compilado. [Wasm en Workers](https://developers.cloudflare.com/workers/runtime-apis/webassembly/javascript/)

~~~js
import wasm from './raw/homly_ssr.wasm';
import { createRenderer } from './bindings/js/index.mjs';

const engine = createRenderer(wasm);
export default {
  fetch(request) {
    if (new URL(request.url).pathname !== '/') return new Response(null, { status: 404 });
    const html = engine.render('<h1 data-bind="title"></h1>', { title: 'Casa Ávila' });
    return new Response(
      '<!doctype html><meta charset="utf-8"><title>Ficha</title>'
      + '<listing-card data-homly-ssr>' + html + '</listing-card>'
      + '<script type="module" src="/card.js"></script>',
      { headers: { 'Content-Type': 'text/html; charset=UTF-8' } },
    );
  },
};
~~~

Configura `wrangler.jsonc` y abre el entorno local con `npx wrangler dev`. [Assets de Workers](https://developers.cloudflare.com/workers/static-assets/)

~~~json
{
  "name": "homly-listing",
  "main": "worker.mjs",
  "compatibility_date": "2026-01-01",
  "assets": { "directory": "./public" }
}
~~~

## Go

En la carpeta que tiene `raw/homly_ssr.wasm` y `public/card.js`, inicializa un módulo con `go mod init example.com/listing`. Instala el paquete con `go get github.com/softronicve/homly-framework/v2/bindings/go/homlyssr@v2.0.0` y ejecuta `go run .` con este `main.go`.

Comparte un `Renderer` entre peticiones. Compila una vez y presta una instancia WASM exclusiva a cada llamada, con hasta 32 renders simultáneos. Una llamada en espera puede cancelarse mediante su contexto. Una llamada que ya entró al motor termina con sus límites activos. `Close` espera los renders activos y libera el runtime.

~~~go
package main

import (
    "context"
    "fmt"
    "log"
    "net/http"
    "os"

    "github.com/softronicve/homly-framework/v2/bindings/go/homlyssr"
)

func main() {
    ctx := context.Background()
    wasm, err := os.ReadFile("raw/homly_ssr.wasm")
    if err != nil { log.Fatal(err) }
    engine, err := homlyssr.New(ctx, wasm)
    if err != nil { log.Fatal(err) }
    defer engine.Close(ctx)

    http.HandleFunc("GET /card.js", func(w http.ResponseWriter, req *http.Request) {
        http.ServeFile(w, req, "public/card.js")
    })
    http.HandleFunc("GET /{$}", func(w http.ResponseWriter, req *http.Request) {
        html, err := engine.Render(req.Context(), "<h1 data-bind=\"title\"></h1>",
            map[string]any{"title": "Casa Ávila"}, homlyssr.Options{})
        if err != nil { http.Error(w, "Render failed", 500); return }
        w.Header().Set("Content-Type", "text/html; charset=UTF-8")
        fmt.Fprint(w, "<!doctype html><meta charset=\"utf-8\"><title>Ficha</title>",
            "<listing-card data-homly-ssr>", html, "</listing-card>",
            "<script type=\"module\" src=\"/card.js\"></script>")
    })
    log.Print(http.ListenAndServe("127.0.0.1:8080", nil))
}
~~~

## Python

Desde la raíz del paquete extraído, instala `wasmtime` con `python -m pip install -r bindings/python/requirements.txt`. Guarda `app.py` y lanza `python app.py`. Comparte un `Renderer` entre hilos. Compila una vez y presta un store y una instancia Wasmtime exclusivos a cada llamada, con hasta 16 renders simultáneos. El contexto espera las llamadas activas al salir y libera los recursos.

~~~python
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path

from bindings.python.homly_ssr import Renderer

with Renderer("raw/homly_ssr.wasm") as engine:
    client = Path("public/card.js").read_bytes()

    class App(BaseHTTPRequestHandler):
        def do_GET(self):
            if self.path == "/card.js":
                body, content_type = client, "text/javascript"
            elif self.path == "/":
                html = engine.render('<h1 data-bind="title"></h1>', {"title": "Casa Ávila"})
                body = (
                    '<!doctype html><meta charset="utf-8"><title>Ficha</title>'
                    '<listing-card data-homly-ssr>' + html + '</listing-card>'
                    '<script type="module" src="/card.js"></script>'
                ).encode("utf-8")
                content_type = "text/html"
            else:
                self.send_error(404)
                return
            self.send_response(200)
            self.send_header("Content-Type", content_type + "; charset=UTF-8")
            self.send_header("Content-Length", str(len(body)))
            self.end_headers()
            self.wfile.write(body)

    with ThreadingHTTPServer(("127.0.0.1", 8080), App) as server:
        server.serve_forever()
~~~

## Gestiona los límites

Los wrappers de JS, Python y Go distinguen `RenderError` con código `limit_exceeded` y el nombre del límite en `limit` (Go usa `Code` y `Limit`). PHP expone `Homly\LimitExceeded`. Traduce ese error a la respuesta HTTP adecuada para tu aplicación. Para una llamada sin isla usa `{ seed: false }`, `{"seed": False}`, un `Options.Seed` que apunte a `false` en Go, o `fragment()` en PHP. [Límites y verificación de binarios](security.md#límites-del-servidor)
