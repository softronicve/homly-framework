"""Synchronous Homly SSR binding for a verified raw WASM asset and wasmtime."""

from __future__ import annotations

import json
from os import PathLike
from threading import Lock
from typing import Any, Mapping

from wasmtime import Engine, Instance, Module, Store


class RenderError(RuntimeError):
    def __init__(
        self, message: str, code: str | None = None, limit: str | None = None
    ) -> None:
        super().__init__(message)
        self.code = code
        self.limit = limit


class Renderer:
    """Load once, render with JSON-native Python values, and close the store."""

    def __init__(self, wasm_path: str | PathLike[str]) -> None:
        engine = Engine()
        store = Store(engine)
        try:
            with Module.from_file(engine, str(wasm_path)) as module:
                exports = Instance(store, module, []).exports(store)
                self._memory = exports["memory"]
                self._alloc = exports["homly_ssr_alloc"]
                self._free_buffer = exports["homly_ssr_free_buffer"]
                self._render = exports["homly_ssr_render"]
                self._free_string = exports["homly_ssr_free_string"]
        except BaseException:
            store.close()
            raise
        self._store: Store | None = store
        self._lock = Lock()

    def __enter__(self) -> Renderer:
        return self

    def __exit__(self, *_: Any) -> None:
        self.close()

    def close(self) -> None:
        with self._lock:
            if self._store is not None:
                self._store.close()
                self._store = None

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
        with self._lock:
            store = self._store
            if store is None:
                raise RenderError("Homly SSR renderer is closed")
            buffers: list[tuple[int, int]] = []
            response = 0
            try:
                for data, limit, maximum in payload:
                    if type(maximum) is int and 0 <= maximum < len(data):
                        raise RenderError(
                            f"render limit exceeded: {limit} ({maximum})",
                            "limit_exceeded",
                            limit,
                        )
                    length = len(data) + 1
                    offset = self._alloc(store, length) & 0xFFFFFFFF
                    if offset == 0:
                        raise RenderError("Could not allocate WebAssembly input")
                    buffers.append((offset, length))
                    self._memory.write(store, data + b"\0", offset)
                response = self._render(store, *(offset for offset, _ in buffers)) & 0xFFFFFFFF
                if not response:
                    raise RenderError("Homly SSR returned a null response")
                result = self._read_response(store, response)
                if result.get("ok") is True and isinstance(result.get("html"), str):
                    return result["html"]
                if result.get("ok") is False and isinstance(result.get("error"), str):
                    raise RenderError(result["error"], result.get("error_code"), result.get("limit"))
                raise RenderError("Homly SSR returned a malformed response")
            finally:
                if response:
                    self._free_string(store, response)
                for offset, length in buffers:
                    self._free_buffer(store, offset, length)

    def _read_response(self, store: Store, offset: int) -> dict[str, Any]:
        # Render may have grown memory. Read from the current store in bounded chunks.
        data = bytearray()
        end = self._memory.data_len(store)
        for position in range(offset, end, 65536):
            chunk = self._memory.read(store, position, min(position + 65536, end))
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
