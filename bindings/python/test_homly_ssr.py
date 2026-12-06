import argparse
import ctypes
import json
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path
from threading import Barrier, Lock, local
from unittest.mock import patch

from homly_ssr import RenderError, Renderer, _WasmInstance


def check_concurrent(render) -> None:
    workers = 16
    start = Barrier(workers)

    def tenant(worker_id: int) -> None:
        start.wait(timeout=10)
        for request in range(8):
            marker = f"tenant-{worker_id:02d}/request-{request:02d}/"
            result = render('<p data-bind="x"></p>', {"x": (marker + "á&") * 128}, {"seed": False})
            assert result == '<p data-bind="x">' + (marker + "á&amp;") * 128 + "</p>", marker

    with ThreadPoolExecutor(max_workers=16) as executor:
        list(executor.map(tenant, range(workers)))


def check_native(path: Path) -> None:
    # CDLL releases the GIL during native calls. Keep the response as a pointer
    # until the owned string has been copied and freed by the Rust library.
    library = ctypes.CDLL(str(path.resolve()))
    render = library.homly_ssr_render
    render.argtypes = [ctypes.c_char_p] * 3
    render.restype = ctypes.c_void_p
    free = library.homly_ssr_free_string
    free.argtypes = [ctypes.c_void_p]
    free.restype = None

    def native_render(template, state, options):
        pointer = render(template.encode(), json.dumps(state).encode(), json.dumps(options).encode())
        assert pointer, "Native renderer returned a null pointer"
        try:
            response = json.loads(ctypes.string_at(pointer).decode("utf-8"))
        finally:
            free(pointer)
        assert response["ok"] is True, response
        return response["html"]

    check_concurrent(native_render)


def check_wasmtime_concurrent(engine: Renderer) -> None:
    start = Barrier(16)
    guard = Lock()
    thread = local()
    stores = set()
    render = _WasmInstance.render

    def wait_at_wasm(instance, inputs):
        if not getattr(thread, "entered", False):
            thread.entered = True
            with guard:
                assert instance.store not in stores, "Concurrent renders shared a Wasmtime store"
                stores.add(instance.store)
            start.wait(timeout=10)
        return render(instance, inputs)

    with patch.object(_WasmInstance, "render", wait_at_wasm):
        check_concurrent(engine.render)
    assert len(stores) == 16


def check(wasm_path: str) -> None:
    with Renderer(wasm_path) as engine:
        assert (
            engine.render("<p data-bind='x'></p>", {"x": "á&" * 80000}, {"seed": False})
            == '<p data-bind="x">' + "á&amp;" * 80000 + "</p>"
        )
        try:
            engine.render(
                '<template data-for="items" data-key="id"><li></li></template>',
                {"items": [{"id": 1}]},
                {"max_loop_items": 0},
            )
        except RenderError as error:
            assert error.code == "limit_exceeded" and error.limit == "max_loop_items"
        else:
            raise AssertionError("Expected the native loop limit")
        assert engine.render("<p>x</p>", options={"seed": False}) == "<p>x</p>"
        check_wasmtime_concurrent(engine)
    try:
        engine.render("<p>x</p>")
    except RenderError as error:
        assert "closed" in str(error)
    else:
        raise AssertionError("Closed renderer accepted a render")


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("wasm", nargs="?", default="target/wasm32-unknown-unknown/release/homly_ssr.wasm")
    parser.add_argument("--native", type=Path)
    arguments = parser.parse_args()
    check(arguments.wasm)
    print("OK Homly SSR Python Wasmtime: UTF-8, limits, recovery, close, 128 renders on 16 threads")
    if arguments.native:
        check_native(arguments.native)
        print("OK Homly SSR Python ctypes: 128 renders on 16 threads")
