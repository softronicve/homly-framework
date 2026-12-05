use std::{
    alloc::{GlobalAlloc, Layout, System},
    cell::Cell,
    ffi::{CStr, c_char},
    ptr::{null, null_mut},
};

use homly_ssr::{homly_ssr_free_string, homly_ssr_render};
use serde_json::{Value, json};

thread_local! {
    static RESPONSE_TO_FREE: Cell<*const u8> = const { Cell::new(null()) };
}

struct TrackedAllocator;

unsafe impl GlobalAlloc for TrackedAllocator {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        // SAFETY: forwarding the layout without changes.
        unsafe { System.alloc(layout) }
    }

    unsafe fn dealloc(&self, pointer: *mut u8, layout: Layout) {
        let _ = RESPONSE_TO_FREE.try_with(|tracked| {
            if tracked.get() == pointer {
                tracked.set(null());
            }
        });
        // SAFETY: forwarding the original allocation and layout.
        unsafe { System.dealloc(pointer, layout) }
    }
}

#[global_allocator]
static ALLOCATOR: TrackedAllocator = TrackedAllocator;

fn call(template: Option<&CStr>, state: Option<&CStr>, options: Option<&CStr>) -> Value {
    let pointer = |input: Option<&CStr>| input.map_or(null::<c_char>(), CStr::as_ptr);
    // SAFETY: each argument is either null or a live C string.
    let response = unsafe { homly_ssr_render(pointer(template), pointer(state), pointer(options)) };
    assert!(!response.is_null());

    // SAFETY: the library returned an owned C string. Copy before giving it back.
    let bytes = unsafe { CStr::from_ptr(response) }.to_bytes().to_owned();
    RESPONSE_TO_FREE.set(response.cast::<u8>());
    // SAFETY: passing the unmodified response back exactly once.
    unsafe { homly_ssr_free_string(response) };
    assert!(
        RESPONSE_TO_FREE.get().is_null(),
        "result allocation was not freed"
    );
    serde_json::from_slice(&bytes).expect("structured response")
}

#[test]
fn abi_returns_html_and_releases_each_response() {
    for _ in 0..128 {
        let actual = call(
            Some(c"<p data-bind=\"x\"></p>"),
            Some(c"{\"x\":\"Red & Blue\"}"),
            Some(c"{\"seed\":false}"),
        );
        assert_eq!(
            actual,
            json!({"ok": true, "html": "<p data-bind=\"x\">Red &amp; Blue</p>"})
        );
    }
    // SAFETY: the ABI defines free(NULL) as a no-op.
    unsafe { homly_ssr_free_string(null_mut()) };
}

#[test]
fn abi_reports_invalid_json_and_template_errors() {
    for (state, options, message) in [
        (c"{", c"{}", "invalid state JSON object"),
        (c"[]", c"{}", "invalid state JSON object"),
        (c"{}", c"{", "invalid options JSON object"),
        (c"{}", c"[]", "invalid options JSON object"),
        (c"{}", c"{\"seed\":\"yes\"}", "invalid options JSON object"),
        (c"{}", c"{\"unknown\":false}", "invalid options JSON object"),
        (c"{}", c"{}", "requiere data-key"),
    ] {
        let result = call(
            Some(c"<template data-for=\"items\"></template>"),
            Some(state),
            Some(options),
        );
        assert_error(result, message);
    }
}

#[test]
fn abi_reports_null_and_non_utf8_inputs() {
    let args = [
        (c"<p></p>", "template"),
        (c"{}", "state JSON"),
        (c"{}", "options JSON"),
    ];
    for (index, (_, name)) in args.iter().enumerate() {
        let mut inputs = args.map(|(arg, _)| Some(arg));
        inputs[index] = None;
        assert_error(
            call(inputs[0], inputs[1], inputs[2]),
            &format!("{name} pointer is null"),
        );

        inputs[index] = Some(c"\xff");
        assert_error(
            call(inputs[0], inputs[1], inputs[2]),
            &format!("{name} is not valid UTF-8"),
        );
    }
    assert_error(call(None, None, None), "template pointer is null");
}

#[test]
fn abi_reports_each_limit_and_releases_its_response() {
    for (template, state, options, limit) in [
        (
            c"<p></p>",
            c"{}",
            c"{\"max_template_bytes\":6}",
            "max_template_bytes",
        ),
        (c"", c"{}", c"{\"max_state_bytes\":1}", "max_state_bytes"),
        (
            c"<template data-for=\"x\" data-key=\"id\"><p></p></template>",
            c"{\"x\":[{\"id\":1}]}",
            c"{\"max_loop_items\":0}",
            "max_loop_items",
        ),
        (
            c"<p><b></b></p>",
            c"{}",
            c"{\"max_nesting_depth\":1}",
            "max_nesting_depth",
        ),
        (
            c"",
            c"{\"x\":[]}",
            c"{\"max_nesting_depth\":1}",
            "max_nesting_depth",
        ),
    ] {
        let result = call(Some(template), Some(state), Some(options));
        assert_eq!(result["error_code"], "limit_exceeded");
        assert_eq!(result["limit"], limit);
        assert_error(result, &format!("render limit exceeded: {limit}"));
    }

    let options = std::ffi::CString::new(" ".repeat(4097)).unwrap();
    let result = call(Some(c""), Some(c"{}"), Some(&options));
    assert_eq!(
        result,
        json!({
            "ok": false,
            "error": "render limit exceeded: max_options_bytes (4096)",
            "error_code": "limit_exceeded",
            "limit": "max_options_bytes",
        })
    );
}

fn assert_error(result: Value, message: &str) {
    assert_eq!(result["ok"], false);
    assert!(result.get("html").is_none());
    assert!(
        result["error"]
            .as_str()
            .is_some_and(|error| error.contains(message)),
        "{result}"
    );
}
