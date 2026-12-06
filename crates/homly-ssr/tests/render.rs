use homly_ssr::{RenderError, RenderOptions, render_template};
use serde_json::{Value, json};

fn fragment(template: &str, state: Value) -> String {
    render_template(
        template,
        &state.to_string(),
        RenderOptions {
            seed: false,
            local: false,
            ..RenderOptions::default()
        },
    )
    .unwrap()
}

#[test]
fn binds_literal_keys_and_uses_client_coercions() {
    let actual = fragment(
        r#"<p data-bind="obj.title">old</p><p data-bind="price"></p><b data-if="label" hidden></b><i data-if="items" hidden></i><span class="fixed stale" data-bind-class="stale:off, active:label"></span>"#,
        json!({"obj": {"title": "nested"}, "obj.title": "literal", "price": 1e21, "label": "0", "items": [], "off": false}),
    );
    assert_eq!(
        actual,
        concat!(
            r#"<p data-bind="obj.title">literal</p><p data-bind="price">1e+21</p>"#,
            r#"<b data-if="label"></b><i data-if="items"></i>"#,
            r#"<span class="fixed active" data-bind-class="stale:off, active:label"></span>"#,
        )
    );
}

#[test]
fn wraps_seed_safely_and_escapes_text_and_attribute_values() {
    let value = "</script><b>&\"' á\u{2028}\u{2029}";
    let state = json!({"x": value});
    let html = render_template(
        r#"<p data-bind="x" data-bind-attr="title:x"></p>"#,
        &state.to_string(),
        RenderOptions::default(),
    )
    .unwrap();
    let (seed, fragment) = html.split_once("</script>").unwrap();
    let seed = seed
        .strip_prefix(r#"<script type="application/json" data-homly-state="">"#)
        .unwrap();
    assert_eq!(serde_json::from_str::<Value>(seed).unwrap(), state);
    assert!(!seed.contains(['<', '>', '&', '\u{2028}', '\u{2029}']));
    let parsed = dom_query::Document::fragment(fragment);
    let p = parsed.select_single("p");
    assert_eq!(p.text().as_ref(), value);
    assert_eq!(p.attr("title").unwrap().as_ref(), value);
    assert!(!fragment.contains("<b>"));
    assert!(fragment.contains("&quot;"));
}

#[test]
fn rejects_bindings_in_raw_text_elements() {
    for tag in [
        "script",
        "style",
        "iframe",
        "xmp",
        "noscript",
        "noembed",
        "noframes",
        "plaintext",
    ] {
        let template = format!(r#"<{tag} data-bind="x"></{tag}>"#);
        let error = render_template(&template, r#"{"x":"text"}"#, RenderOptions::default());
        assert!(
            matches!(error, Err(RenderError::Template(_))),
            "{tag}: {error:?}"
        );
    }
}

#[test]
fn keeps_child_ownership_and_marks_valid_list_rows_in_source_order() {
    let actual = fragment(
        concat!(
            r#"<child-card data-homly-ssr><i data-bind="currency">own</i></child-card>"#,
            r#"<template data-for="items" data-key="id" data-index="pos">"#,
            r#"<p><b data-bind="pos"></b> <i data-bind="currency"></i><input data-model="input"></p>"#,
            r#"<div>second root</div></template>"#,
        ),
        json!({"currency":"USD","items":[null, {"id":null}, {"id":1}, {"id":1}, {"id":2,"currency":"VES","pos":50}]}),
    );
    assert!(
        actual.contains(
            r#"<child-card data-homly-ssr=""><i data-bind="currency">own</i></child-card>"#
        )
    );
    let rows = actual.split_once("</template>").unwrap().1;
    assert_eq!(
        rows,
        concat!(
            r#"<p data-homly-key="1"><b data-bind="pos">2</b> <i data-bind="currency">USD</i><input data-model="input"></p>"#,
            r#"<p data-homly-key="2"><b data-bind="pos">4</b> <i data-bind="currency">VES</i><input data-model="input"></p>"#,
        )
    );
}

#[test]
fn clones_rows_in_the_template_context_and_preserves_foreign_attributes() {
    let table = fragment(
        r#"<table><tbody><template data-for="rows" data-key="id"><tr><td data-bind="id"></td></tr></template></tbody></table>"#,
        json!({"rows": [{"id": 1}]}),
    );
    assert!(
        table.contains(
            r#"</template><tr data-homly-key="1"><td data-bind="id">1</td></tr></tbody>"#
        )
    );

    let svg = fragment(
        r#"<svg><a href="/keep" xlink:href="/old" data-bind-attr="xlink:href:url"></a></svg>"#,
        json!({"url": "mailto:hello@example.com"}),
    );
    assert!(svg.contains(r#"<a href="/keep" xlink:href="mailto:hello@example.com""#));

    let blocked = fragment(
        r#"<svg><a href="/keep" xlink:href="/old" data-bind-attr="xlink:href:url"></a></svg>"#,
        json!({"url": "data:image/png;base64,AAAA"}),
    );
    assert!(!blocked.contains(r#"xlink:href=""#));
}

#[test]
fn applies_security_and_boolean_semantics_through_the_renderer() {
    let template = concat!(
        r#"<a data-bind-attr="HREF:link, title:title, ONCLICK:x" href="/old"></a>"#,
        r#"<iframe data-bind-attr="SRCDOC:x"></iframe>"#,
        r#"<video data-bind-attr="poster:poster"></video>"#,
        r#"<button disabled data-bind-attr="DISABLED:off, ARIA-PRESSED:off, formaction:local"></button>"#,
    );
    let state = json!({
        "link": "http://cdn.example/path",
        "title": "javascript:texto",
        "x": "<p>x</p>",
        "poster": "data:image/gif;base64,R0lGODlh",
        "off": false,
        "local": "http://api.localhost:8190/x",
    });
    let html = render_template(
        template,
        &state.to_string(),
        RenderOptions {
            seed: false,
            local: true,
            ..RenderOptions::default()
        },
    )
    .unwrap();
    assert_eq!(
        html,
        concat!(
            r#"<a data-bind-attr="HREF:link, title:title, ONCLICK:x" title="javascript:texto"></a>"#,
            r#"<iframe data-bind-attr="SRCDOC:x"></iframe>"#,
            r#"<video data-bind-attr="poster:poster" poster="data:image/gif;base64,R0lGODlh"></video>"#,
            r#"<button data-bind-attr="DISABLED:off, ARIA-PRESSED:off, formaction:local" aria-pressed="false" formaction="http://api.localhost:8190/x"></button>"#,
        )
    );
}

#[test]
fn resolves_numeric_fields_in_array_items() {
    let actual = fragment(
        r#"<template data-for="rows" data-key="0"><p data-bind="1"></p></template>"#,
        json!({"rows": [[1, "row"], [2, null], []]}),
    );
    assert!(actual.ends_with(r#"</template><p data-bind="1" data-homly-key="1">row</p><p data-bind="1" data-homly-key="2"></p>"#));
}
