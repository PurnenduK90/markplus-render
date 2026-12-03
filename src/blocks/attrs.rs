//    Copyright [2026] [Purnendu Kumar]
//
//    Licensed under the Apache License, Version 2.0 (the "License");
//    you may not use this file except in compliance with the License.
//    You may obtain a copy of the License at
//
//        http://www.apache.org/licenses/LICENSE-2.0
//
//    Unless required by applicable law or agreed to in writing, software
//    distributed under the License is distributed on an "AS IS" BASIS,
//    WITHOUT WARRANTIES OR CONDITIONS OF ANY KIND, either express or implied.
//    See the License for the specific language governing permissions and
//    limitations under the License.

//! Shared AST `v2.0` attribute formatting utilities across HTML, Typst, and Markdown renderers.

use serde_json::{Map, Value};
use std::fmt::Write;

use crate::filters::escape_html;

/// Non-`data-*` HTML element kinds for strict attribute allowlisting.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HtmlAttrTarget {
    Heading,
    Link,
    Image,
}

/// Check if an attribute key is syntactically safe to emit in HTML (`[a-zA-Z0-9_:-]+`).
pub fn is_safe_attr_key(key: &str) -> bool {
    !key.is_empty()
        && key
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | ':'))
}

/// Check whether an unprefixed HTML attribute key is safe on the target element.
///
/// Rejects event handlers (`on*`), `style`, `srcdoc`, and arbitrary attributes.
/// Permits `data-*`, `aria-*`, safe global semantics (`lang`, `dir`, `role`,
/// `hidden`, `tabindex`, `title`), and safe element-specific attributes.
pub fn is_safe_unprefixed_html_attr(key: &str, target: Option<HtmlAttrTarget>) -> bool {
    if !is_safe_attr_key(key) {
        return false;
    }
    let lower = key.to_ascii_lowercase();
    if lower.starts_with("data-") || lower.starts_with("aria-") {
        return true;
    }
    if matches!(
        lower.as_str(),
        "lang" | "dir" | "role" | "hidden" | "tabindex" | "title"
    ) {
        return true;
    }
    match target {
        Some(HtmlAttrTarget::Link) => {
            matches!(
                lower.as_str(),
                "target" | "rel" | "hreflang" | "type" | "download" | "referrerpolicy"
            )
        }
        Some(HtmlAttrTarget::Image) => {
            matches!(
                lower.as_str(),
                "width" | "height" | "loading" | "decoding" | "fetchpriority" | "referrerpolicy"
            )
        }
        Some(HtmlAttrTarget::Heading) => false,
        None => matches!(
            lower.as_str(),
            "target" | "rel" | "width" | "height" | "loading" | "decoding"
        ),
    }
}

/// Check if an identifier is safe to emit as a Typst `<label>`.
pub fn is_safe_typst_label(id: &str) -> bool {
    !id.is_empty()
        && id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | ':' | '.'))
}

/// Append ` id="..."` to an HTML open tag if `id` is non-empty.
pub fn push_html_id(out: &mut String, id: Option<&str>) {
    if let Some(id_val) = id.filter(|s| !s.is_empty()) {
        write!(out, " id=\"{}\"", escape_html(id_val)).unwrap();
    }
}

/// Collect class names from `base_classes` followed by `node["classes"]`, deduplicated cleanly.
pub fn collect_html_classes<'a>(base_classes: &[&'a str], node: &'a Value) -> Vec<String> {
    let mut classes: Vec<String> = base_classes
        .iter()
        .filter(|s| !s.is_empty())
        .map(|s| (*s).to_string())
        .collect();
    if let Some(arr) = node.get("classes").and_then(Value::as_array) {
        for item in arr {
            if let Some(cls) = item.as_str().filter(|s| !s.is_empty())
                && !classes.iter().any(|c| c == cls)
            {
                classes.push(cls.to_string());
            }
        }
    }
    classes
}

/// Append ` class="..."` if there is at least one class.
pub fn push_html_class_list(out: &mut String, classes: &[String]) {
    if !classes.is_empty() {
        let joined = classes.join(" ");
        write!(out, " class=\"{}\"", escape_html(&joined)).unwrap();
    }
}

/// Append `attrs` entries onto an HTML open tag using an element-specific allowlist.
pub fn push_html_attrs_for(
    out: &mut String,
    attrs: Option<&Map<String, Value>>,
    target: HtmlAttrTarget,
    skip_keys: &[&str],
) {
    push_html_attrs_inner(out, attrs, false, Some(target), skip_keys);
}

/// Append `attrs` entries onto an HTML open tag.
///
/// When `data_prefix` is `true`, keys are prefixed with `data-` (if not already
/// prefixed) so extension parameters remain valid HTML custom attributes and DOM hooks.
/// When `data_prefix` is `false`, only safe allowlisted attributes (`data-*`, `aria-*`,
/// and standard non-scripted semantics) are emitted.
pub fn push_html_attrs(
    out: &mut String,
    attrs: Option<&Map<String, Value>>,
    data_prefix: bool,
    skip_keys: &[&str],
) {
    push_html_attrs_inner(out, attrs, data_prefix, None, skip_keys);
}

fn push_html_attrs_inner(
    out: &mut String,
    attrs: Option<&Map<String, Value>>,
    data_prefix: bool,
    target: Option<HtmlAttrTarget>,
    skip_keys: &[&str],
) {
    let Some(map) = attrs else {
        return;
    };
    let mut keys: Vec<&String> = map.keys().collect();
    keys.sort();
    for key in keys {
        if skip_keys.contains(&key.as_str()) || !is_safe_attr_key(key) {
            continue;
        }
        if !data_prefix && !is_safe_unprefixed_html_attr(key, target) {
            continue;
        }
        let val = &map[key];
        let attr_name = if data_prefix && !key.starts_with("data-") {
            format!("data-{key}")
        } else {
            key.clone()
        };
        match val {
            Value::Bool(true) => write!(out, " {attr_name}").unwrap(),
            Value::Bool(false) | Value::Null => {}
            Value::String(s) => write!(out, " {attr_name}=\"{}\"", escape_html(s)).unwrap(),
            Value::Number(n) => write!(out, " {attr_name}=\"{n}\"").unwrap(),
            Value::Array(arr) => {
                let parts: Vec<String> = arr
                    .iter()
                    .filter_map(|v| match v {
                        Value::String(s) => Some(s.clone()),
                        Value::Number(n) => Some(n.to_string()),
                        Value::Bool(b) => Some(b.to_string()),
                        _ => None,
                    })
                    .collect();
                write!(out, " {attr_name}=\"{}\"", escape_html(&parts.join(" "))).unwrap();
            }
            Value::Object(_) => {}
        }
    }
}

/// Sanitize a string into a safe CSS / class slug segment.
pub fn sanitize_class_token(s: &str) -> String {
    s.chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || matches!(c, '-' | '_') {
                c
            } else {
                '-'
            }
        })
        .collect()
}

/// Format unified MarkPlus `{ #id .class key=val }` block for Markdown output.
///
/// When `leading_name` is `Some(name)` (for `widget`), the leading token is placed
/// inside braces (`{name ...}`). Otherwise returns `""` when no id/classes/attrs exist.
pub fn format_markdown_attrs(leading_name: Option<&str>, node: &Value) -> String {
    let mut tokens: Vec<String> = Vec::new();
    if let Some(name) = leading_name
        && !name.is_empty()
    {
        tokens.push(name.to_string());
    }
    if let Some(id) = node
        .get("id")
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty())
    {
        tokens.push(format!("#{id}"));
    }
    if let Some(classes) = node.get("classes").and_then(Value::as_array) {
        for cls in classes {
            if let Some(c) = cls.as_str().filter(|s| !s.is_empty()) {
                tokens.push(format!(".{c}"));
            }
        }
    }
    if let Some(attrs) = node.get("attrs").and_then(Value::as_object) {
        let mut keys: Vec<&String> = attrs.keys().collect();
        keys.sort();
        for key in keys {
            match &attrs[key] {
                Value::Bool(true) => tokens.push(format!("{key}=true")),
                Value::Bool(false) => tokens.push(format!("{key}=false")),
                Value::Number(n) => tokens.push(format!("{key}={n}")),
                Value::String(s) => tokens.push(format!("{key}={}", format_md_attr_str(s))),
                Value::Array(arr) => {
                    let items: Vec<String> = arr
                        .iter()
                        .filter_map(|v| match v {
                            Value::String(s) => Some(format_md_array_item(s)),
                            Value::Number(n) => Some(n.to_string()),
                            Value::Bool(b) => Some(b.to_string()),
                            _ => None,
                        })
                        .collect();
                    tokens.push(format!("{key}=[{}]", items.join(",")));
                }
                Value::Null | Value::Object(_) => {}
            }
        }
    }

    if tokens.is_empty() {
        String::new()
    } else {
        format!("{{{}}}", tokens.join(" "))
    }
}

fn format_md_attr_str(s: &str) -> String {
    let is_ambiguous_bare = s.is_empty()
        || s == "true"
        || s == "false"
        || s.parse::<i64>().is_ok()
        || s.parse::<f64>().is_ok()
        || s.starts_with('#')
        || s.starts_with('.')
        || s.chars().any(|c| {
            c.is_whitespace() || matches!(c, '"' | '\'' | '=' | '{' | '}' | '[' | ']' | ',' | '\\')
        });

    if !is_ambiguous_bare {
        s.to_string()
    } else {
        let escaped = s.replace('\\', "\\\\").replace('"', "\\\"");
        format!("\"{escaped}\"")
    }
}

fn format_md_array_item(s: &str) -> String {
    if !s.is_empty()
        && !s
            .chars()
            .any(|c| c.is_whitespace() || matches!(c, '"' | '\'' | ',' | ']' | '[' | '\\'))
    {
        s.to_string()
    } else {
        let escaped = s.replace('\\', "\\\\").replace('"', "\\\"");
        format!("\"{escaped}\"")
    }
}
