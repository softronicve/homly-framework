use std::{
    ffi::{CStr, CString, c_char},
    panic::catch_unwind,
};

use serde::Serialize;

use crate::RenderError;

#[derive(Serialize)]
#[serde(untagged)]
enum Response {
    Success {
        ok: bool,
        html: String,
    },
    Error {
        ok: bool,
        error: String,
        #[serde(skip_serializing_if = "Option::is_none")]
        error_code: Option<&'static str>,
        #[serde(skip_serializing_if = "Option::is_none")]
        limit: Option<&'static str>,
    },
}

/// Render and return an owned UTF-8 C string containing the JSON response.
///
/// # Safety
///
/// Each non-null argument must point to a readable NUL-terminated string for the
/// duration of the call. The result must be released with homly_ssr_free_string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn homly_ssr_render(
    template_ptr: *const c_char,
    state_json_ptr: *const c_char,
    options_json_ptr: *const c_char,
) -> *mut c_char {
    let result = catch_unwind(|| {
        let input = |ptr: *const c_char, name: &str| {
            if ptr.is_null() {
                return Err(RenderError::Input(format!("{name} pointer is null")));
            }
            // SAFETY: the caller guarantees the validity of non-null inputs.
            unsafe { CStr::from_ptr(ptr) }
                .to_str()
                .map_err(|_| RenderError::Input(format!("{name} is not valid UTF-8")))
        };
        crate::render_from_json(
            input(template_ptr, "template")?,
            input(state_json_ptr, "state JSON")?,
            input(options_json_ptr, "options JSON")?,
        )
    })
    .unwrap_or_else(|_| Err(RenderError::Input("internal rendering error".into())));

    let response = match result {
        Ok(html) => Response::Success { ok: true, html },
        Err(error) => {
            let limit = match error {
                RenderError::LimitExceeded { limit, .. } => Some(limit),
                _ => None,
            };
            Response::Error {
                ok: false,
                error: error.to_string(),
                error_code: limit.map(|_| "limit_exceeded"),
                limit,
            }
        }
    };
    serde_json::to_vec(&response)
        .ok()
        .and_then(|json| CString::new(json).ok())
        .unwrap_or_else(|| CString::from(c"{\"ok\":false,\"error\":\"internal response error\"}"))
        .into_raw()
}

/// Release a response produced by homly_ssr_render. A null pointer is a no-op.
///
/// # Safety
///
/// A non-null pointer must be a live response from this library. The caller
/// must neither alter its length nor release it twice.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn homly_ssr_free_string(ptr: *mut c_char) {
    if !ptr.is_null() {
        // SAFETY: ownership of the original CString is transferred back here.
        drop(unsafe { CString::from_raw(ptr) });
    }
}

#[cfg(target_arch = "wasm32")]
mod linear_memory {
    use std::{
        alloc::{Layout, alloc_zeroed, dealloc},
        ptr::null_mut,
    };

    #[unsafe(no_mangle)]
    pub extern "C" fn homly_ssr_alloc(len: u32) -> *mut u8 {
        let Ok(layout) = Layout::array::<u8>(len as usize) else {
            return null_mut();
        };
        if layout.size() == 0 {
            return null_mut();
        }
        // SAFETY: this is a valid nonzero layout. A failed allocation returns null.
        unsafe { alloc_zeroed(layout) }
    }

    // The host supplies an offset and the original allocation length.
    #[unsafe(no_mangle)]
    pub unsafe extern "C" fn homly_ssr_free_buffer(ptr: *mut u8, len: u32) {
        if !ptr.is_null() {
            let layout = Layout::array::<u8>(len as usize).expect("original buffer layout");
            // SAFETY: the host gives back the allocation and original layout.
            unsafe { dealloc(ptr, layout) };
        }
    }
}
