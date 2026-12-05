using Workerd = import "/workerd/workerd.capnp";

const smoke :Workerd.Config = (
  services = [(
    name = "homly-ssr",
    worker = (
      compatibilityDate = "2026-01-01",
      modules = [
        (name = "worker.mjs", esModule = embed "workerd.mjs"),
        (name = "renderer.mjs", esModule = embed "../../bindings/js/index.mjs"),
        (name = "homly_ssr.wasm", wasm = embed "../../target/wasm32-unknown-unknown/release/homly_ssr.wasm"),
      ],
    ),
  )],
);
