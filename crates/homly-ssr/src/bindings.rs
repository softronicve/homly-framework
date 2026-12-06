use std::collections::HashSet;

use dom_query::{NodeData, NodeRef, Selection};
use html5ever::{Attribute, QualName, ns};
use serde_json::Value;

use crate::{
    RenderError,
    limits::{Budget, TreeCost},
    url_policy::attr_allowed,
};

struct Scope<'a> {
    state: &'a Value,
    parent: Option<&'a Scope<'a>>,
    index: Option<(&'a str, Value)>,
}

impl Scope<'_> {
    fn own(&self, key: &str) -> Option<&Value> {
        self.index
            .as_ref()
            .filter(|(name, _)| *name == key)
            .map(|(_, index)| index)
            .or_else(|| field(self.state, key))
    }

    fn get(&self, key: &str) -> Option<&Value> {
        self.own(key)
            .or_else(|| self.parent.and_then(|parent| parent.own(key)))
    }
}

pub(crate) fn render(
    root: NodeRef<'_>,
    state: &Value,
    local: bool,
    budget: &mut Budget,
) -> Result<(), RenderError> {
    bind_scope(
        root,
        &Scope {
            state,
            parent: None,
            index: None,
        },
        local,
        budget,
    )
}

fn bind_scope(
    root: NodeRef<'_>,
    scope: &Scope<'_>,
    local: bool,
    budget: &mut Budget,
) -> Result<(), RenderError> {
    let mut pending = root.element_children();
    pending.reverse();
    let mut lists = Vec::new();

    // Bind scalars before inserting rows. Template contents enter the walk
    // only when cloned for an item.
    while let Some(node) = pending.pop() {
        let name = node.node_name().unwrap_or_default();
        if node.has_attr("data-homly-ssr") && name.contains('-') {
            continue;
        }
        bind_element(node, &name, scope, local, budget)?;
        if name.as_ref() == "template" {
            if node.has_attr("data-for") {
                lists.push(node);
            }
        } else if !raw_text(&name) {
            pending.extend(node.element_children().into_iter().rev());
        }
    }

    for template in lists {
        bind_list(template, scope, local, budget)?;
    }
    Ok(())
}

fn bind_element(
    node: NodeRef<'_>,
    name: &str,
    scope: &Scope<'_>,
    local: bool,
    budget: &mut Budget,
) -> Result<(), RenderError> {
    if let Some(value) = node.attr("data-bind").and_then(|key| scope.get(&key)) {
        if raw_text(name) {
            return Err(RenderError::Template(format!(
                "data-bind is unsafe on <{name}>"
            )));
        }
        let text = html_value(text(value));
        budget.charge(1, text.len())?;
        node.set_text(text);
    }

    if let Some(value) = node.attr("data-if").and_then(|key| scope.get(&key)) {
        if truthy(value) {
            node.remove_attr("hidden");
        } else {
            budget.charge(1, "hidden".len())?;
            node.set_attr("hidden", "");
        }
    }

    if let Some(spec) = node.attr("data-bind-class") {
        bind_classes(node, &spec, scope, budget)?;
    }

    if let Some(spec) = node.attr("data-bind-attr") {
        for (attr, key) in pairs(&spec, true) {
            if let Some(value) = scope.get(key) {
                bind_attr(node, attr, value, local, budget)?;
            }
        }
    }

    Ok(())
}

fn bind_classes(
    node: NodeRef<'_>,
    spec: &str,
    scope: &Scope<'_>,
    budget: &mut Budget,
) -> Result<(), RenderError> {
    let existing = node.attr("class").unwrap_or_default();
    let mut tokens: Vec<&str> = existing.split_ascii_whitespace().collect();
    let mut changed = false;
    for (class, key) in pairs(spec, false) {
        if class.bytes().any(|byte| byte.is_ascii_whitespace()) {
            continue;
        }
        if let Some(value) = scope.get(key) {
            let present = tokens.contains(&class);
            match (truthy(value), present) {
                (true, false) => {
                    tokens.push(class);
                    changed = true;
                }
                (false, true) => {
                    tokens.retain(|&token| token != class);
                    changed = true;
                }
                _ => {}
            }
        }
    }
    if changed {
        let classes = tokens.join(" ");
        budget.charge(1, classes.len())?;
        node.set_attr("class", &classes);
    }
    Ok(())
}

fn bind_list(
    template: NodeRef<'_>,
    scope: &Scope<'_>,
    local: bool,
    budget: &mut Budget,
) -> Result<(), RenderError> {
    let array_key = template.attr("data-for").unwrap_or_default();
    let key_field = template
        .attr("data-key")
        .filter(|key| !key.is_empty())
        .ok_or_else(|| {
            RenderError::Template(format!("data-for=\"{array_key}\" requiere data-key"))
        })?;
    let Some(Value::Array(items)) = scope.own(&array_key) else {
        return Ok(());
    };
    budget.visit_items(items.len())?;
    if items.is_empty() {
        return Ok(());
    }
    let Some(fragment_id) = template.element_ref().and_then(|el| el.template_contents) else {
        return Ok(());
    };
    let fragment = template.tree.get_unchecked(&fragment_id);
    let Some(first_element) = fragment.first_element_child() else {
        return Ok(());
    };

    // Keep the live template untouched. A disposable source fragment lets
    // append_selection copy the row, including any nested template contents.
    let row_cost = TreeCost::measure(first_element, budget.depth)?;
    budget.charge_tree(row_cost)?;
    budget.charge(4, 0)?;
    let source = first_element.to_fragment();
    let source = Selection::from(source.html_root().element_children());
    let wrapper = template.tree.new_element("div");
    let wrapper_selection = Selection::from(wrapper);
    let index_name = template.attr("data-index").filter(|name| !name.is_empty());
    let mut keys = HashSet::new();
    let mut anchor = template;

    for (index, item) in items.iter().enumerate() {
        let Some(key) = field(item, key_field.as_ref()).filter(|key| !key.is_null()) else {
            continue;
        };
        let key = html_value(text(key));
        budget.charge(0, key.len())?;
        if !keys.insert(key.clone()) {
            continue;
        }

        budget.charge_tree(row_cost)?;
        budget.charge(1, "data-homly-key".len() + key.len())?;
        wrapper_selection.append_selection(&source);
        let row_scope = Scope {
            state: item,
            parent: Some(scope),
            index: index_name
                .as_ref()
                .map(|name| (name.as_ref(), Value::from(index))),
        };
        bind_scope(wrapper, &row_scope, local, budget)?;
        if let Some(row) = wrapper.first_element_child() {
            row.set_attr("data-homly-key", &key);
            anchor.insert_after(&row);
            anchor = row;
        }
        wrapper.remove_children();
    }

    Ok(())
}

fn pairs(spec: &str, attributes: bool) -> impl Iterator<Item = (&str, &str)> {
    spec.split(',').filter_map(move |pair| {
        let pair = pair.trim();
        let colon = if attributes {
            pair.rfind(':')
        } else {
            pair.find(':')
        }?;
        let (name, key) = (pair[..colon].trim(), pair[colon + 1..].trim());
        (!name.is_empty() && !key.is_empty()).then_some((name, key))
    })
}

fn bind_attr(
    node: NodeRef<'_>,
    attr: &str,
    value: &Value,
    local: bool,
    budget: &mut Budget,
) -> Result<(), RenderError> {
    if attr
        .chars()
        .any(|ch| ch.is_control() || ch.is_whitespace() || "\"'<>/=\x60".contains(ch))
    {
        return Ok(());
    }
    let lowercase = attr.to_ascii_lowercase();
    let raw = match value {
        Value::Null => None,
        Value::String(value) if value.is_empty() => None,
        Value::Bool(false) if !lowercase.starts_with("aria-") => None,
        Value::Bool(true) if !lowercase.starts_with("aria-") => Some(String::new()),
        value => Some(text(value)),
    };
    let allowed = raw
        .filter(|raw| attr_allowed(&lowercase, raw, local))
        .map(html_value);
    if let Some(value) = &allowed {
        budget.charge(1, attr.len() + value.len())?;
    }

    node.update(|node| {
        let NodeData::Element(element) = &mut node.data else {
            return;
        };
        let name = match (&element.name.ns, lowercase.as_str()) {
            (namespace, _) if *namespace == ns!(html) => {
                QualName::new(None, ns!(), lowercase.as_str().into())
            }
            (_, "xlink:href") => QualName::new(Some("xlink".into()), ns!(xlink), "href".into()),
            _ => QualName::new(None, ns!(), attr.into()),
        };

        let existing = element
            .attrs
            .iter()
            .position(|attribute| attribute.name == name);
        match (existing, allowed) {
            (Some(index), Some(value)) => element.attrs[index].value = value.as_str().into(),
            (None, Some(value)) => element.attrs.push(Attribute {
                name,
                value: value.as_str().into(),
            }),
            (Some(index), None) => {
                element.attrs.remove(index);
            }
            (None, None) => {}
        }
    });
    Ok(())
}

fn html_value(value: String) -> String {
    if value.contains('\0') {
        value.replace('\0', "\u{fffd}")
    } else {
        value
    }
}

fn raw_text(name: &str) -> bool {
    matches!(
        name,
        "script" | "style" | "xmp" | "iframe" | "noembed" | "noframes" | "noscript" | "plaintext"
    )
}

fn field<'a>(value: &'a Value, key: &str) -> Option<&'a Value> {
    match value {
        Value::Object(fields) => fields.get(key),
        Value::Array(items) => {
            let index: usize = key.parse().ok()?;
            (index.to_string() == key)
                .then(|| items.get(index))
                .flatten()
        }
        _ => None,
    }
}

fn truthy(value: &Value) -> bool {
    match value {
        Value::Null => false,
        Value::Bool(value) => *value,
        Value::Number(value) => value.as_f64().is_some_and(|number| number != 0.0),
        Value::String(value) => !value.is_empty(),
        Value::Array(_) | Value::Object(_) => true,
    }
}

fn text(value: &Value) -> String {
    match value {
        Value::Null => String::new(),
        Value::Bool(value) => value.to_string(),
        Value::Number(value) => {
            let number = value.as_f64().unwrap_or_default();
            ryu_js::Buffer::new().format(number).to_owned()
        }
        Value::String(value) => value.clone(),
        Value::Array(values) => values.iter().map(text).collect::<Vec<_>>().join(","),
        Value::Object(_) => "[object Object]".into(),
    }
}
