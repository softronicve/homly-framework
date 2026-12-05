import sys

from homly_ssr import RenderError, Renderer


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
    try:
        engine.render("<p>x</p>")
    except RenderError as error:
        assert "closed" in str(error)
    else:
        raise AssertionError("Closed renderer accepted a render")


if __name__ == "__main__":
    check(sys.argv[1] if len(sys.argv) > 1 else "target/wasm32-unknown-unknown/release/homly_ssr.wasm")
    print("OK Homly SSR Python: UTF-8, limits, recovery and close")
