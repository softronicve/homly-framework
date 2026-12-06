use dom_query::Document;
use homly_ssr::{
    RenderError, RenderOptions, homly_ssr_free_string, homly_ssr_render, render_template,
};
use serde_json::{Value, json};
use std::ffi::{CStr, CString};

fn native(template: &[u8], state: &[u8], options: &[u8]) -> Value {
    let args = [template, state, options].map(|bytes| CString::new(bytes).unwrap());
    // SAFETY: all inputs are live, NUL-terminated buffers.
    let ptr = unsafe { homly_ssr_render(args[0].as_ptr(), args[1].as_ptr(), args[2].as_ptr()) };
    assert!(!ptr.is_null());
    // SAFETY: take a copy before returning ownership of the original response.
    let bytes = unsafe { CStr::from_ptr(ptr) }.to_bytes().to_owned();
    unsafe { homly_ssr_free_string(ptr) };
    serde_json::from_slice(&bytes).expect("the ABI always returns a JSON object")
}

fn next(seed: &mut u64, bound: usize) -> usize {
    *seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1);
    ((*seed >> 32) as usize) % bound
}

#[test]
fn generated_inputs_are_deterministic_and_round_trip_across_the_abi() {
    let templates = [
        r#"<p data-bind="v" data-bind-attr="title:v"><b>old</b></p>"#,
        r#"<div data-bind-class="one:v, :v, bad token:v" data-if="v" hidden></div>"#,
        r#"<template data-for="rows" data-key="id" data-index="pos"><p data-bind="pos"></p></template>"#,
        r#"<template data-for="rows" data-key=""><b></b></template>"#,
        r#"<svg><a data-bind-attr="xlink:href:v, title:v"></a></svg>"#,
        r#"<p data-bind="" title='á🦊'><b>"#,
        r#"<table><tbody><template data-for="rows" data-key="id"><tr><td data-bind="v"></td></tr></template>"#,
    ];
    let values = [
        "",
        "0",
        "🦊\u{10ffff}",
        "x\0y",
        "</ScRiPt><p data-probe>&",
        "\u{2028}\u{2029}",
    ];
    let mut seed = 0x50de_0012;
    let (mut successes, mut errors) = (0, 0);
    for case in 0..768 {
        let full = templates[next(&mut seed, templates.len())];
        let text = values[next(&mut seed, values.len())];
        let template = if case % 3 == 0 {
            let end = next(&mut seed, full.len());
            &full[..full.floor_char_boundary(end)]
        } else {
            full
        };
        let state = match case % 11 {
            0 => r#"{"v":"unterminated"#.to_owned(),
            1 => r#"{"v":"\uD800"}"#.to_owned(),
            2 => r#"{"v":"first","v":"last","":true}"#.to_owned(),
            3 => r#"{"v":[[[[[]]]]]}"#.to_owned(),
            _ => json!({"v":text,"":text,"rows":[null, {"id":null}, {"id":0}, {"id":"0"}, {"id":""}, {"id":""}]}).to_string(),
        };
        let options = RenderOptions {
            seed: case % 2 == 0,
            max_template_bytes: 1 + next(&mut seed, full.len() * 3),
            max_state_bytes: 1 + next(&mut seed, state.len() * 3),
            max_loop_items: next(&mut seed, 10),
            max_nesting_depth: next(&mut seed, 10),
            ..RenderOptions::default()
        };
        let settings = json!({
            "seed": options.seed, "max_template_bytes": options.max_template_bytes,
            "max_state_bytes": options.max_state_bytes, "max_loop_items": options.max_loop_items,
            "max_nesting_depth": options.max_nesting_depth,
        })
        .to_string();
        let reply = native(template.as_bytes(), state.as_bytes(), settings.as_bytes());
        match render_template(template, &state, options) {
            Ok(html) => {
                successes += 1;
                assert_eq!(reply, json!({"ok":true,"html":html}), "case {case}");
                assert!(!html.contains('\0'), "raw NUL in HTML, case {case}");
                let dom = Document::fragment(html.as_str());
                let island = dom.select("script[data-homly-state]");
                assert_eq!(island.length(), usize::from(options.seed), "case {case}");
                assert!(
                    dom.select("[data-probe]").is_empty(),
                    "state escaped its binding"
                );
                if options.seed {
                    let parsed: Value = serde_json::from_str(&island.text()).unwrap();
                    assert_eq!(
                        parsed,
                        serde_json::from_str::<Value>(&state).unwrap(),
                        "case {case}"
                    );
                }
            }
            Err(error) => {
                errors += 1;
                assert_eq!(reply["ok"], false, "case {case}");
                assert_eq!(reply["error"], error.to_string());
                assert!(reply.get("html").is_none());
                if let RenderError::LimitExceeded { limit, .. } = error {
                    assert_eq!(reply["error_code"], "limit_exceeded");
                    assert_eq!(reply["limit"], limit);
                }
            }
        }
    }
    assert!(
        successes > 100 && errors > 100,
        "success={successes}, errors={errors}"
    );
}

#[test]
fn invalid_c_utf8_is_rejected_in_each_argument() {
    for invalid in [
        b"\x80".as_slice(),
        b"\xc0\xaf",
        b"\xed\xa0\x80",
        b"\xf4\x90\x80\x80",
        b"\xf0\x9f\x92",
    ] {
        for index in 0..3 {
            let mut args = [b"<p></p>".as_slice(), b"{}", b"{}"];
            args[index] = invalid;
            let reply = native(args[0], args[1], args[2]);
            assert_eq!(reply["ok"], false);
            assert!(
                reply["error"]
                    .as_str()
                    .unwrap()
                    .ends_with("is not valid UTF-8")
            );
            assert!(reply.get("html").is_none());
        }
    }
}
