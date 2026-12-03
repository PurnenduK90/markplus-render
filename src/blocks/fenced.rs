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

use serde_json::Value;
use std::fmt::Write;

use crate::blocks::RenderBlock;
use crate::blocks::attrs::{
    collect_html_classes, format_markdown_attrs, push_html_attrs, push_html_class_list,
    push_html_id,
};
use crate::filters::escape_html;

pub struct FencedRenderer;

fn safe_html_text(text: &str) -> String {
    html_escape::encode_text(text).into_owned()
}

fn backtick_fence(raw: &str) -> String {
    let mut best = 0usize;
    let mut cur = 0usize;
    for ch in raw.chars() {
        if ch == '`' {
            cur += 1;
            best = best.max(cur);
        } else {
            cur = 0;
        }
    }
    "`".repeat(best.max(2) + 1)
}

impl RenderBlock for FencedRenderer {
    fn render_html(node: &Value, out: &mut String) {
        let name = node.get("name").and_then(Value::as_str).unwrap_or("");

        if let Some(plugin) = crate::plugin::get_plugin(crate::plugin::PluginType::Fenced, name) {
            plugin.render_html(node, out);
            return;
        }

        let raw = node.get("raw").and_then(Value::as_str).unwrap_or("");
        let id = node.get("id").and_then(Value::as_str);
        let classes = collect_html_classes(&[], node);
        let attrs = node.get("attrs").and_then(Value::as_object);

        out.push_str("<pre");
        push_html_id(out, id);
        push_html_class_list(out, &classes);
        push_html_attrs(out, attrs, true, &["id", "class"]);
        out.push_str("><code");
        if !name.is_empty() {
            let lang = escape_html(name);
            write!(out, " class=\"language-{lang}\"").unwrap();
        }
        out.push('>');
        out.push_str(&safe_html_text(raw));
        if !raw.is_empty() && !raw.ends_with('\n') {
            out.push('\n');
        }
        out.push_str("</code></pre>\n");
    }

    fn render_typst(node: &Value, out: &mut String) {
        let name = node.get("name").and_then(Value::as_str).unwrap_or("");

        if let Some(plugin) = crate::plugin::get_plugin(crate::plugin::PluginType::Fenced, name) {
            plugin.render_typst(node, out);
            return;
        }

        let raw = node.get("raw").and_then(Value::as_str).unwrap_or("");
        let fence = backtick_fence(raw);
        writeln!(out, "{fence}{name}").unwrap();
        out.push_str(raw);
        if !raw.is_empty() && !raw.ends_with('\n') {
            out.push('\n');
        }
        writeln!(out, "{fence}\n").unwrap();
    }

    fn render_markdown(node: &Value, out: &mut String) {
        let name = node.get("name").and_then(Value::as_str).unwrap_or("");

        if let Some(plugin) = crate::plugin::get_plugin(crate::plugin::PluginType::Fenced, name) {
            plugin.render_markdown(node, out);
            return;
        }

        let raw = node.get("raw").and_then(Value::as_str).unwrap_or("");
        let fence = backtick_fence(raw);
        let attr_block = format_markdown_attrs(None, node);

        out.push_str(&fence);
        out.push_str(name);
        if !attr_block.is_empty() {
            if !name.is_empty() {
                out.push(' ');
            }
            out.push_str(&attr_block);
        }
        out.push('\n');
        out.push_str(raw);
        if !raw.is_empty() && !raw.ends_with('\n') {
            out.push('\n');
        }
        writeln!(out, "{fence}\n").unwrap();
    }
}
