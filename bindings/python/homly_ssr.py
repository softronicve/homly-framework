"""Synchronous Homly SSR binding for a verified raw WASM asset and wasmtime."""

from __future__ import annotations

import json
from contextlib import ExitStack
from os import PathLike
from threading import Condition
from typing import Any, Mapping

from wasmtime import Engine, Instance, Module, Store

_MAX_CONCURRENT_RENDERS = 16
_MAX_IDLE_INSTANCES = 8
_MAX_IDLE_MEMORY_BYTES = 8 << 20


class RenderError(RuntimeError):
    def __init__(
        self, message: str, code: str | None = None, limit: str | None = None
    ) -> None:
        super().__init__(message)
        self.code = code
        self.limit = limit


class Renderer:
    """Compile once and lease a separate Wasm instance per concurrent render."""

    def __init__(self, wasm_path: str | PathLike[str]) -> None:
        with ExitStack() as cleanup:
            self._engine = Engine()
            cleanup.callback(self._engine.close)
            self._module = Module.from_file(self._engine, str(wasm_path))
            cleanup.callback(self._module.close)
            self._idle = [_WasmInstance(self._engine, self._module)]
            cleanup.pop_all()
        self._condition = Condition()
        self._active = 0
        self._closed = False

    def __enter__(self) -> Renderer:
        return self

    def __exit__(self, *_: Any) -> None:
        self.close()

    def close(self) -> None:
        with self._condition:
            self._closed = True
            self._condition.notify_all()
            self._condition.wait_for(lambda: self._active == 0)
            while self._idle:
                self._idle.pop().store.close()
            self._module.close()
            self._engine.close()

    def render(
        self,
        template: str,
        state: Mapping[str, Any] | None = None,
        options: Mapping[str, Any] | None = None,
    ) -> str:
        if "\0" in template:
            raise ValueError("The template contains a NUL byte")
        settings = dict(options or {})
        payload = (
            (template.encode(), "max_template_bytes", settings.get("max_template_bytes", 262144)),
            (_json(dict(state or {})), "max_state_bytes", settings.get("max_state_bytes", 1048576)),
            (_json(settings), "max_options_bytes", 4096),
        )
        for data, limit, maximum in payload:
            if type(maximum) is int and 0 <= maximum < len(data):
                raise RenderError(
                    f"render limit exceeded: {limit} ({maximum})",
                    "limit_exceeded",
                    limit,
                )
        with self._condition:
            self._condition.wait_for(lambda: self._closed or self._active < _MAX_CONCURRENT_RENDERS)
            if self._closed:
                raise RenderError("Homly SSR renderer is closed")
            instance = self._idle.pop() if self._idle else None
            self._active += 1

        reusable = False
        try:
            if instance is None:
                instance = _WasmInstance(self._engine, self._module)
            html = instance.render(tuple(data for data, _, _ in payload))
            reusable = instance.memory.data_len(instance.store) <= _MAX_IDLE_MEMORY_BYTES
            return html
        finally:
            try:
                with self._condition:
                    if instance is not None and reusable and len(self._idle) < _MAX_IDLE_INSTANCES:
                        self._idle.append(instance)
                        instance = None
                if instance is not None:
                    instance.store.close()
            finally:
                with self._condition:
                    self._active -= 1
                    self._condition.notify_all()


class _WasmInstance:
    def __init__(self, engine: Engine, module: Module) -> None:
        self.store = Store(engine)
        try:
            self.store.set_limits(memory_size=128 << 20)
            exports = Instance(self.store, module, []).exports(self.store)
            self.memory = exports["memory"]
            self._alloc = exports["homly_ssr_alloc"]
            self._free_buffer = exports["homly_ssr_free_buffer"]
            self._render = exports["homly_ssr_render"]
            self._free_string = exports["homly_ssr_free_string"]
        except BaseException:
            self.store.close()
            raise

    def render(self, inputs: tuple[bytes, ...]) -> str:
        store = self.store
        with ExitStack() as allocations:
            offsets = []
            for data in inputs:
                length = len(data) + 1
                offset = self._alloc(store, length) & 0xFFFFFFFF
                if offset == 0:
                    raise RenderError("Could not allocate WebAssembly input")
                allocations.callback(self._free_buffer, store, offset, length)
                self.memory.write(store, data + b"\0", offset)
                offsets.append(offset)
            response = self._render(store, *offsets) & 0xFFFFFFFF
            if not response:
                raise RenderError("Homly SSR returned a null response")
            allocations.callback(self._free_string, store, response)
            result = self._read_response(response)
            if result.get("ok") is True and isinstance(result.get("html"), str):
                return result["html"]
            if result.get("ok") is False and isinstance(result.get("error"), str):
                raise RenderError(result["error"], result.get("error_code"), result.get("limit"))
            raise RenderError("Homly SSR returned a malformed response")

    def _read_response(self, offset: int) -> dict[str, Any]:
        # Render may have grown memory. Read from the current store in bounded chunks.
        store = self.store
        data = bytearray()
        end = self.memory.data_len(store)
        for position in range(offset, end, 65536):
            chunk = self.memory.read(store, position, min(position + 65536, end))
            terminator = chunk.find(b"\0")
            if terminator >= 0:
                data.extend(chunk[:terminator])
                result = json.loads(data.decode("utf-8"))
                if isinstance(result, dict):
                    return result
                raise RenderError("Homly SSR returned a malformed response")
            data.extend(chunk)
        raise RenderError("Homly SSR returned an unterminated response")


def _json(value: dict[str, Any]) -> bytes:
    return json.dumps(value, ensure_ascii=False, allow_nan=False, separators=(",", ":")).encode()
