use std::io::{self, Write};

use dom_query::{NodeData, NodeRef};

use crate::{RenderError, RenderOptions};

pub(crate) const MAX_OPTIONS_BYTES: usize = 4096;
const MAX_RENDERED_BYTES: usize = 8 * 1024 * 1024;
const MAX_RENDERED_NODES: usize = 100_000;

pub(crate) fn check(limit: &'static str, used: usize, maximum: usize) -> Result<(), RenderError> {
    if used > maximum {
        return Err(RenderError::LimitExceeded { limit, maximum });
    }
    Ok(())
}

// Check before serde allocates containers. Brackets inside strings do not
// affect depth. Serde remains responsible for validating JSON syntax.
pub(crate) fn check_json_depth(json: &str, maximum: usize) -> Result<(), RenderError> {
    let (mut depth, mut quoted, mut escaped) = (0_usize, false, false);
    for byte in json.bytes() {
        if quoted {
            if escaped {
                escaped = false;
            } else if byte == b'\\' {
                escaped = true;
            } else if byte == b'"' {
                quoted = false;
            }
            continue;
        }
        match byte {
            b'"' => quoted = true,
            b'{' | b'[' => {
                depth += 1;
                check("max_nesting_depth", depth, maximum)?;
            }
            b'}' | b']' => depth = depth.saturating_sub(1),
            _ => {}
        }
    }
    Ok(())
}

#[derive(Clone, Copy, Default)]
pub(crate) struct TreeCost {
    nodes: usize,
    bytes: usize,
}

impl TreeCost {
    pub(crate) fn measure(root: NodeRef<'_>, maximum: usize) -> Result<Self, RenderError> {
        let mut cost = Self::default();
        let mut pending = vec![(root, 0)];
        while let Some((node, depth)) = pending.pop() {
            check("max_nesting_depth", depth, maximum)?;
            cost.nodes += 1;
            node.query(|node| match &node.data {
                NodeData::Element(element) => {
                    cost.bytes += element.name.local.len();
                    for attr in &element.attrs {
                        cost.nodes += 1;
                        cost.bytes += attr.name.local.len() + attr.value.len();
                    }
                    if let Some(fragment) = element.template_contents {
                        pending.push((root.tree.get_unchecked(&fragment), depth));
                    }
                }
                NodeData::Text { contents } | NodeData::Comment { contents } => {
                    cost.bytes += contents.len();
                }
                _ => {}
            });
            check("max_rendered_nodes", cost.nodes, MAX_RENDERED_NODES)?;
            check("max_rendered_bytes", cost.bytes, MAX_RENDERED_BYTES)?;
            pending.extend(
                node.children_it(true)
                    .map(|child| (child, depth + usize::from(child.is_element()))),
            );
        }
        Ok(cost)
    }
}

pub(crate) struct Budget {
    pub(crate) depth: usize,
    loop_items: usize,
    max_loop_items: usize,
    built: TreeCost,
}

impl Budget {
    pub(crate) fn new(options: RenderOptions) -> Self {
        Self {
            // serde_json supports at most 127 nested containers.
            depth: options.max_nesting_depth.min(127),
            loop_items: 0,
            max_loop_items: options.max_loop_items,
            built: TreeCost::default(),
        }
    }

    pub(crate) fn visit_items(&mut self, count: usize) -> Result<(), RenderError> {
        self.loop_items = self.loop_items.saturating_add(count);
        check("max_loop_items", self.loop_items, self.max_loop_items)
    }

    pub(crate) fn charge_tree(&mut self, cost: TreeCost) -> Result<(), RenderError> {
        self.charge(cost.nodes, cost.bytes)
    }

    pub(crate) fn charge(&mut self, nodes: usize, bytes: usize) -> Result<(), RenderError> {
        self.built.nodes = self.built.nodes.saturating_add(nodes);
        self.built.bytes = self.built.bytes.saturating_add(bytes);
        check("max_rendered_nodes", self.built.nodes, MAX_RENDERED_NODES)?;
        check("max_rendered_bytes", self.built.bytes, MAX_RENDERED_BYTES)
    }
}

#[derive(Default)]
pub(crate) struct HtmlBuffer(pub(crate) Vec<u8>);

impl Write for HtmlBuffer {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        check(
            "max_rendered_bytes",
            self.0.len().saturating_add(bytes.len()),
            MAX_RENDERED_BYTES,
        )
        .map_err(|error| io::Error::new(io::ErrorKind::FileTooLarge, error))?;
        self.0.write(bytes)
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

pub(crate) fn html_error(error: io::Error) -> RenderError {
    if error.kind() == io::ErrorKind::FileTooLarge {
        RenderError::LimitExceeded {
            limit: "max_rendered_bytes",
            maximum: MAX_RENDERED_BYTES,
        }
    } else {
        RenderError::Html(error)
    }
}

#[cfg(test)]
mod tests {
    use crate::{RenderError, RenderOptions, render_template};

    fn expect_limit(template: &str, state: &str, options: RenderOptions, expected: &str) {
        assert!(
            matches!(render_template(template, state, options),
                Err(RenderError::LimitExceeded { limit, .. }) if limit == expected),
            "{expected}"
        );
    }

    #[test]
    fn checks_utf8_byte_limits_before_parsing() {
        let template = "<p>á</p>";
        let state = r#"{"v":"á"}"#;
        let mut options = RenderOptions {
            max_template_bytes: template.len(),
            max_state_bytes: state.len(),
            ..RenderOptions::default()
        };
        assert!(render_template(template, state, options).is_ok());
        options.max_template_bytes -= 1;
        expect_limit(template, state, options, "max_template_bytes");
        options.max_template_bytes += 1;
        options.max_state_bytes -= 1;
        expect_limit(template, state, options, "max_state_bytes");
    }

    #[test]
    fn counts_nested_loop_items_across_render_even_for_skipped_rows() {
        let template = concat!(
            r#"<template data-for="rows" data-key="id"><section>"#,
            r#"<template data-for="kids" data-key="id"><b></b></template>"#,
            r#"</section></template>"#,
        );
        let state = r#"{"rows":[null,{"id":1,"kids":[{"id":1},{"id":2}]},{"id":2,"kids":[null]}]}"#;
        let mut options = RenderOptions {
            max_loop_items: 6,
            ..RenderOptions::default()
        };
        assert!(render_template(template, state, options).is_ok());
        options.max_loop_items -= 1;
        expect_limit(template, state, options, "max_loop_items");
    }

    #[test]
    fn checks_json_and_html_depth_including_inert_templates() {
        let options = RenderOptions {
            max_nesting_depth: 2,
            ..RenderOptions::default()
        };
        assert!(render_template("<p><b>x</b></p>", r#"{"x":["[{\"}]"]}"#, options).is_ok());
        expect_limit("<p></p>", r#"{"x":[[]]}"#, options, "max_nesting_depth");
        expect_limit(
            "<template><p><b>x</b></p></template>",
            "{}",
            options,
            "max_nesting_depth",
        );
    }

    #[test]
    fn stops_expansion_from_individually_small_inputs() {
        let options = RenderOptions {
            seed: false,
            ..RenderOptions::default()
        };
        let template = r#"<p data-bind="value"></p>"#.repeat(40);
        let state = serde_json::json!({"value":"a".repeat(256 * 1024)}).to_string();
        expect_limit(&template, &state, options, "max_rendered_bytes");

        let template = format!(
            r#"<template data-for="rows" data-key="id"><div>{}</div></template>"#,
            "<i></i>".repeat(200),
        );
        let rows: Vec<_> = (0..1000).map(|id| serde_json::json!({"id": id})).collect();
        let state = serde_json::json!({"rows": rows}).to_string();
        expect_limit(&template, &state, options, "max_rendered_nodes");
    }
}
