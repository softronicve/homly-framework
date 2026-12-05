//! Homly server-side rendering for native and WebAssembly hosts.

mod bindings;
mod ffi;
mod limits;
mod url_policy;

use std::{error::Error, fmt, io::Write};

use limits::{Budget, HtmlBuffer, TreeCost};

use dom_query::{Document, SerializableNodeRef};
use html5ever::{serialize, serialize::SerializeOpts};
use serde::Deserialize;
use serde_json::{Map, Value};

pub use ffi::{homly_ssr_free_string, homly_ssr_render};

/// Per-render settings. The default includes a hydration seed and requires HTTPS
/// for absolute web URLs.
#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct RenderOptions {
    /// Prepend the hydration seed to the fragment.
    pub seed: bool,
    /// Allow HTTP to loopback hosts in an explicitly local deployment.
    pub local: bool,
    /// Maximum UTF-8 bytes of template input.
    pub max_template_bytes: usize,
    /// Maximum UTF-8 bytes of JSON state input.
    pub max_state_bytes: usize,
    /// Maximum total number of items considered by all list bindings.
    pub max_loop_items: usize,
    /// Maximum nesting of HTML elements and JSON containers, capped at 127.
    pub max_nesting_depth: usize,
}

impl Default for RenderOptions {
    fn default() -> Self {
        Self {
            seed: true,
            local: false,
            max_template_bytes: 256 * 1024,
            max_state_bytes: 1024 * 1024,
            max_loop_items: 10_000,
            max_nesting_depth: 64,
        }
    }
}

/// Errors returned before a rendered fragment can be emitted.
#[derive(Debug)]
pub enum RenderError {
    /// The state could not be decoded as a JSON object.
    State(serde_json::Error),
    /// Invalid options JSON.
    Options(serde_json::Error),
    /// Invalid input supplied by a foreign caller.
    Input(String),
    /// A render exceeded an input or expansion limit.
    LimitExceeded { limit: &'static str, maximum: usize },
    /// A template directive is invalid or uses an unsupported context.
    Template(String),
    /// The HTML tree could not be serialized.
    Html(std::io::Error),
}

impl fmt::Display for RenderError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::State(error) => write!(f, "invalid state JSON object: {error}"),
            Self::Options(error) => write!(f, "invalid options JSON object: {error}"),
            Self::LimitExceeded { limit, maximum } => {
                write!(f, "render limit exceeded: {limit} ({maximum})")
            }
            Self::Input(error) | Self::Template(error) => f.write_str(error),
            Self::Html(error) => write!(f, "could not serialize HTML: {error}"),
        }
    }
}

impl Error for RenderError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::State(error) | Self::Options(error) => Some(error),
            Self::Html(error) => Some(error),
            _ => None,
        }
    }
}

/// Render a trusted component template against a JSON object of initial state.
///
/// The returned HTML is the content of the component host. Set the host's
/// data-homly-ssr attribute in the application so the client adopts the fragment.
pub fn render_template(
    template: &str,
    state_json: &str,
    options: RenderOptions,
) -> Result<String, RenderError> {
    limits::check(
        "max_template_bytes",
        template.len(),
        options.max_template_bytes,
    )?;
    limits::check("max_state_bytes", state_json.len(), options.max_state_bytes)?;
    let mut budget = Budget::new(options);
    limits::check_json_depth(state_json, budget.depth)?;

    let state: Map<String, Value> = serde_json::from_str(state_json).map_err(RenderError::State)?;
    let document = Document::fragment(template);
    let root = document.html_root();
    budget.charge_tree(TreeCost::measure(root, budget.depth)?)?;
    let state = Value::Object(state);
    bindings::render(root, &state, options.local, &mut budget)?;

    let mut html = HtmlBuffer::default();
    if options.seed {
        hydration_seed(&state, &mut html)?;
    }
    serialize(
        &mut html,
        &SerializableNodeRef::from(root),
        SerializeOpts {
            scripting_enabled: false,
            ..SerializeOpts::default()
        },
    )
    .map_err(limits::html_error)?;
    String::from_utf8(html.0).map_err(|error| {
        RenderError::Html(std::io::Error::new(std::io::ErrorKind::InvalidData, error))
    })
}

fn hydration_seed(state: &Value, html: &mut HtmlBuffer) -> Result<(), RenderError> {
    // PHP's associative decoder serializes the empty root object as [].
    let json = if state.as_object().is_some_and(Map::is_empty) {
        "[]".into()
    } else {
        serde_json::to_string(state).map_err(RenderError::State)?
    };
    html.write_all(br#"<script type="application/json" data-homly-state="">"#)
        .map_err(limits::html_error)?;
    let mut utf8 = [0; 4];
    for ch in json.chars() {
        let escaped = match ch {
            '<' => r"\u003C",
            '>' => r"\u003E",
            '&' => r"\u0026",
            '/' => r"\/",
            '\u{2028}' => r"\u2028",
            '\u{2029}' => r"\u2029",
            ch => ch.encode_utf8(&mut utf8),
        };
        html.write_all(escaped.as_bytes())
            .map_err(limits::html_error)?;
    }
    html.write_all(b"</script>").map_err(limits::html_error)
}

fn render_from_json(
    template: &str,
    state_json: &str,
    options_json: &str,
) -> Result<String, RenderError> {
    limits::check(
        "max_options_bytes",
        options_json.len(),
        limits::MAX_OPTIONS_BYTES,
    )?;
    let parse_options = || {
        let options: Map<String, Value> = serde_json::from_str(options_json)?;
        serde_json::from_value::<RenderOptions>(Value::Object(options))
    };
    let options = parse_options().map_err(RenderError::Options)?;
    render_template(template, state_json, options)
}

/// Render a component fragment for a JavaScript host using wasm-bindgen glue.
#[cfg(feature = "wasm")]
#[wasm_bindgen::prelude::wasm_bindgen]
pub fn render(
    template: &str,
    state_json: &str,
    options_json: &str,
) -> Result<String, wasm_bindgen::JsValue> {
    render_from_json(template, state_json, options_json)
        .map_err(|error| wasm_bindgen::JsValue::from_str(&error.to_string()))
}
