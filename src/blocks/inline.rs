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

use crate::blocks::attrs::{
    HtmlAttrTarget, collect_html_classes, format_markdown_attrs, is_safe_typst_label,
    push_html_attrs, push_html_attrs_for, push_html_class_list, push_html_id, sanitize_class_token,
};
use crate::blocks::footnote::{
    alloc_html_footnote_ref, claim_typst_label, has_typst_label, resolve_typst_footnote_ref,
};
use crate::blocks::math::render_typst_math;
use crate::filters::{
    escape_html, escape_markdown_text, escape_typst, escape_typst_string, sanitize_and_escape_href,
};

fn safe_html_text(text: &str) -> String {
    html_escape::encode_text(text).into_owned()
}

fn widget_children(node: &Value) -> Vec<Value> {
    if let Some(ch) = node.get("children").and_then(Value::as_array) {
        return ch.clone();
    }
    if let Some(text) = node.get("text").and_then(Value::as_str)
        && !text.is_empty()
    {
        return vec![serde_json::json!({ "t": "text", "text": text })];
    }
    Vec::new()
}

fn image_alt_text(node: &Value) -> String {
    if let Some(ch) = node.get("children").and_then(Value::as_array) {
        return collect_text(ch);
    }
    node.get("alt")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string()
}

fn max_backtick_run(s: &str) -> usize {
    let mut best = 0usize;
    let mut cur = 0usize;
    for ch in s.chars() {
        if ch == '`' {
            cur += 1;
            best = best.max(cur);
        } else {
            cur = 0;
        }
    }
    best
}

pub fn render_html_inline(children: &[Value], out: &mut String) {
    for child in children {
        let t = child.get("t").and_then(Value::as_str).unwrap_or("");
        match t {
            "text" => {
                let text = child.get("text").and_then(Value::as_str).unwrap_or("");
                out.push_str(&safe_html_text(text));
            }
            "strong" => {
                out.push_str("<strong>");
                if let Some(ch) = child.get("children").and_then(Value::as_array) {
                    render_html_inline(ch, out);
                }
                out.push_str("</strong>");
            }
            "em" => {
                out.push_str("<em>");
                if let Some(ch) = child.get("children").and_then(Value::as_array) {
                    render_html_inline(ch, out);
                }
                out.push_str("</em>");
            }
            "code_span" | "code" => {
                out.push_str("<code>");
                let text = child.get("text").and_then(Value::as_str).unwrap_or("");
                out.push_str(&safe_html_text(text));
                out.push_str("</code>");
            }
            "link" => {
                let href = child.get("href").and_then(Value::as_str).unwrap_or("");
                let safe_href = sanitize_and_escape_href(href, false);
                let title = child.get("title").and_then(Value::as_str).unwrap_or("");
                let id = child.get("id").and_then(Value::as_str);
                let classes = collect_html_classes(&[], child);
                let attrs = child.get("attrs").and_then(Value::as_object);

                write!(out, "<a href=\"{safe_href}\"").unwrap();
                if !title.is_empty() {
                    write!(out, " title=\"{}\"", escape_html(title)).unwrap();
                }
                push_html_id(out, id);
                push_html_class_list(out, &classes);
                push_html_attrs_for(
                    out,
                    attrs,
                    HtmlAttrTarget::Link,
                    &["href", "title", "id", "class"],
                );
                out.push('>');
                if let Some(ch) = child.get("children").and_then(Value::as_array) {
                    render_html_inline(ch, out);
                }
                out.push_str("</a>");
            }
            "image" => {
                let src = child.get("src").and_then(Value::as_str).unwrap_or("");
                let safe_src = sanitize_and_escape_href(src, true);
                let alt = image_alt_text(child);
                let title = child.get("title").and_then(Value::as_str).unwrap_or("");
                let id = child.get("id").and_then(Value::as_str);
                let classes = collect_html_classes(&[], child);
                let attrs = child.get("attrs").and_then(Value::as_object);

                write!(out, "<img src=\"{safe_src}\" alt=\"{}\"", escape_html(&alt)).unwrap();
                if !title.is_empty() {
                    write!(out, " title=\"{}\"", escape_html(title)).unwrap();
                }
                push_html_id(out, id);
                push_html_class_list(out, &classes);
                push_html_attrs_for(
                    out,
                    attrs,
                    HtmlAttrTarget::Image,
                    &["src", "alt", "title", "id", "class"],
                );
                out.push('>');
            }
            "math_inline" => {
                let src = child.get("src").and_then(Value::as_str).unwrap_or("");
                write!(
                    out,
                    "<span class=\"math-inline\" data-math=\"{}\">${}$</span>",
                    escape_html(src),
                    safe_html_text(src)
                )
                .unwrap();
            }
            "hard_break" => {
                out.push_str("<br>\n");
            }
            "del" => {
                out.push_str("<del>");
                if let Some(ch) = child.get("children").and_then(Value::as_array) {
                    render_html_inline(ch, out);
                }
                out.push_str("</del>");
            }
            "sup" => {
                out.push_str("<sup>");
                if let Some(ch) = child.get("children").and_then(Value::as_array) {
                    render_html_inline(ch, out);
                }
                out.push_str("</sup>");
            }
            "sub" => {
                out.push_str("<sub>");
                if let Some(ch) = child.get("children").and_then(Value::as_array) {
                    render_html_inline(ch, out);
                }
                out.push_str("</sub>");
            }
            "footnote_ref" => {
                let label = child.get("label").and_then(Value::as_str).unwrap_or("");
                let (fn_target, ref_id) = alloc_html_footnote_ref(label);
                let safe_lbl = safe_html_text(label);
                write!(
                    out,
                    "<sup><a href=\"#{fn_target}\" id=\"{ref_id}\">[{safe_lbl}]</a></sup>"
                )
                .unwrap();
            }
            "task_marker" => {
                let checked = child
                    .get("checked")
                    .and_then(Value::as_bool)
                    .unwrap_or(false);
                if checked {
                    out.push_str(
                        "<input type=\"checkbox\" class=\"task-list-item-checkbox\" disabled checked> ",
                    );
                } else {
                    out.push_str(
                        "<input type=\"checkbox\" class=\"task-list-item-checkbox\" disabled> ",
                    );
                }
            }
            "raw_html" => {
                let html = child.get("html").and_then(Value::as_str).unwrap_or("");
                out.push_str(html);
            }
            "widget" => {
                let name = child.get("name").and_then(Value::as_str).unwrap_or("");
                if let Some(plugin) =
                    crate::plugin::get_plugin(crate::plugin::PluginType::Widget, name)
                {
                    plugin.render_html(child, out);
                } else {
                    let widget_cls = format!("mp-widget-{}", sanitize_class_token(name));
                    let classes = collect_html_classes(&["mp-widget", &widget_cls], child);
                    let id = child.get("id").and_then(Value::as_str);
                    let attrs = child.get("attrs").and_then(Value::as_object);
                    let ch = widget_children(child);

                    out.push_str("<span");
                    push_html_id(out, id);
                    push_html_class_list(out, &classes);
                    push_html_attrs(out, attrs, true, &["id", "class"]);
                    out.push('>');
                    render_html_inline(&ch, out);
                    out.push_str("</span>");
                }
            }
            _ => {
                let text = child.get("text").and_then(Value::as_str).unwrap_or("");
                out.push_str(&safe_html_text(text));
            }
        }
    }
}

pub fn render_typst_inline(children: &[Value], out: &mut String) {
    let mut pieces: Vec<String> = Vec::with_capacity(children.len());
    for child in children {
        let mut piece = String::new();
        render_typst_inline_single(child, &mut piece);
        pieces.push(piece);
    }

    for i in 0..pieces.len() {
        let piece = &pieces[i];
        let next_starts_call_cont = pieces
            .get(i + 1)
            .is_some_and(|nxt| nxt.starts_with('(') || nxt.starts_with('['));
        let is_bare_typst_call =
            piece.starts_with('#') && (piece.ends_with(']') || piece.ends_with(')'));

        if next_starts_call_cont && is_bare_typst_call {
            out.push('[');
            out.push_str(piece);
            out.push(']');
        } else {
            out.push_str(piece);
        }
    }
}

fn render_typst_inline_single(child: &Value, out: &mut String) {
    let t = child.get("t").and_then(Value::as_str).unwrap_or("");
    match t {
        "text" => {
            let text = child.get("text").and_then(Value::as_str).unwrap_or("");
            out.push_str(&escape_typst(text));
        }
        "strong" => {
            out.push_str("#strong[");
            if let Some(ch) = child.get("children").and_then(Value::as_array) {
                render_typst_inline(ch, out);
            }
            out.push(']');
        }
        "em" => {
            out.push_str("#emph[");
            if let Some(ch) = child.get("children").and_then(Value::as_array) {
                render_typst_inline(ch, out);
            }
            out.push(']');
        }
        "code_span" | "code" => {
            let text = child.get("text").and_then(Value::as_str).unwrap_or("");
            if !text.is_empty() && !text.contains('`') {
                write!(out, "`{text}`").unwrap();
            } else {
                write!(out, "#raw(\"{}\")", escape_typst_string(text)).unwrap();
            }
        }
        "link" => {
            let href = child.get("href").and_then(Value::as_str).unwrap_or("");
            let mut label_buf = String::new();
            if let Some(ch) = child.get("children").and_then(Value::as_array) {
                render_typst_inline(ch, &mut label_buf);
            }
            if href.is_empty() {
                out.push_str(&label_buf);
            } else if let Some(fragment) = href.strip_prefix('#') {
                if is_safe_typst_label(fragment) && has_typst_label(fragment) {
                    write!(out, "#link(<{fragment}>)[{label_buf}]").unwrap();
                } else {
                    out.push_str(&label_buf);
                }
            } else {
                write!(out, "#link(\"{}\")[{label_buf}]", escape_typst_string(href)).unwrap();
            }
        }
        "image" => {
            let src = child.get("src").and_then(Value::as_str).unwrap_or("");
            let alt = image_alt_text(child);
            if src.is_empty()
                || src.starts_with("http://")
                || src.starts_with("https://")
                || src.starts_with("data:")
            {
                let caption = if alt.is_empty() { src } else { &alt };
                write!(
                    out,
                    "#box(stroke: 0.5pt + luma(160), inset: (x: 4pt, y: 2pt), radius: 2pt)[#text(size: 8.5pt, fill: luma(90))[Image: {}]]",
                    escape_typst(caption)
                )
                .unwrap();
            } else if alt.is_empty() {
                write!(out, "#image(\"{}\")", escape_typst_string(src)).unwrap();
            } else {
                write!(
                    out,
                    "#image(\"{}\", alt: \"{}\")",
                    escape_typst_string(src),
                    escape_typst_string(&alt)
                )
                .unwrap();
            }
            if let Some(id) = child
                .get("id")
                .and_then(Value::as_str)
                .filter(|s| claim_typst_label(s))
            {
                write!(out, "<{id}>").unwrap();
            }
        }
        "math_inline" => {
            let src = child.get("src").and_then(Value::as_str).unwrap_or("");
            out.push_str(&render_typst_math(src, false));
        }
        "hard_break" => {
            out.push_str("\\ \n");
        }
        "del" => {
            out.push_str("#strike[");
            if let Some(ch) = child.get("children").and_then(Value::as_array) {
                render_typst_inline(ch, out);
            }
            out.push(']');
        }
        "sup" => {
            out.push_str("#super[");
            if let Some(ch) = child.get("children").and_then(Value::as_array) {
                render_typst_inline(ch, out);
            }
            out.push(']');
        }
        "sub" => {
            out.push_str("#sub[");
            if let Some(ch) = child.get("children").and_then(Value::as_array) {
                render_typst_inline(ch, out);
            }
            out.push(']');
        }
        "footnote_ref" => {
            let label = child.get("label").and_then(Value::as_str).unwrap_or("");
            if !resolve_typst_footnote_ref(label, out) {
                write!(out, "\\[^{}\\]", escape_typst(label)).unwrap();
            }
        }
        "task_marker" => {
            let checked = child
                .get("checked")
                .and_then(Value::as_bool)
                .unwrap_or(false);
            if checked {
                out.push_str("#sym.ballot.check ");
            } else {
                out.push_str("#sym.ballot ");
            }
        }
        "raw_html" => {
            // Inline raw HTML is omitted from Typst source cleanly.
        }
        "widget" => {
            let name = child.get("name").and_then(Value::as_str).unwrap_or("");
            if let Some(plugin) = crate::plugin::get_plugin(crate::plugin::PluginType::Widget, name)
            {
                plugin.render_typst(child, out);
            } else {
                let ch = widget_children(child);
                out.push_str("#box(fill: luma(240), inset: 2pt, radius: 2pt)[");
                render_typst_inline(&ch, out);
                out.push(']');
            }
        }
        _ => {
            let text = child.get("text").and_then(Value::as_str).unwrap_or("");
            out.push_str(&escape_typst(text));
        }
    }
}

fn format_md_link_dest(url: &str) -> String {
    if url.is_empty()
        || url.chars().any(|c| {
            c.is_whitespace() || c.is_ascii_control() || matches!(c, '(' | ')' | '<' | '>')
        })
    {
        let escaped = url
            .replace('\\', "\\\\")
            .replace('<', "\\<")
            .replace('>', "\\>");
        format!("<{escaped}>")
    } else {
        url.to_string()
    }
}

pub fn render_markdown_inline(children: &[Value], out: &mut String) {
    for child in children {
        let t = child.get("t").and_then(Value::as_str).unwrap_or("");
        match t {
            "text" => {
                let text = child.get("text").and_then(Value::as_str).unwrap_or("");
                let at_line_start = out.is_empty() || out.ends_with('\n');
                out.push_str(&escape_markdown_text(text, at_line_start));
            }
            "strong" => {
                out.push_str("**");
                if let Some(ch) = child.get("children").and_then(Value::as_array) {
                    render_markdown_inline(ch, out);
                }
                out.push_str("**");
            }
            "em" => {
                out.push('*');
                if let Some(ch) = child.get("children").and_then(Value::as_array) {
                    render_markdown_inline(ch, out);
                }
                out.push('*');
            }
            "code_span" | "code" => {
                let text = child.get("text").and_then(Value::as_str).unwrap_or("");
                let fence_len = max_backtick_run(text) + 1;
                let fence = "`".repeat(fence_len);
                let pad = text.starts_with('`') || text.ends_with('`');
                if pad {
                    write!(out, "{fence} {text} {fence}").unwrap();
                } else {
                    write!(out, "{fence}{text}{fence}").unwrap();
                }
            }
            "link" => {
                let href = child.get("href").and_then(Value::as_str).unwrap_or("");
                let dest = format_md_link_dest(href);
                let title = child.get("title").and_then(Value::as_str).unwrap_or("");
                let attr_block = format_markdown_attrs(None, child);
                out.push('[');
                if let Some(ch) = child.get("children").and_then(Value::as_array) {
                    render_markdown_inline(ch, out);
                }
                if title.is_empty() {
                    write!(out, "]({dest})").unwrap();
                } else {
                    let escaped_title = title.replace('\\', "\\\\").replace('"', "\\\"");
                    write!(out, "]({dest} \"{escaped_title}\")").unwrap();
                }
                out.push_str(&attr_block);
            }
            "image" => {
                let src = child.get("src").and_then(Value::as_str).unwrap_or("");
                let dest = format_md_link_dest(src);
                let title = child.get("title").and_then(Value::as_str).unwrap_or("");
                let attr_block = format_markdown_attrs(None, child);
                out.push_str("![");
                if let Some(ch) = child.get("children").and_then(Value::as_array) {
                    render_markdown_inline(ch, out);
                } else if let Some(alt) = child.get("alt").and_then(Value::as_str) {
                    out.push_str(&escape_markdown_text(alt, false));
                }
                if title.is_empty() {
                    write!(out, "]({dest})").unwrap();
                } else {
                    let escaped_title = title.replace('\\', "\\\\").replace('"', "\\\"");
                    write!(out, "]({dest} \"{escaped_title}\")").unwrap();
                }
                out.push_str(&attr_block);
            }
            "math_inline" => {
                let src = child.get("src").and_then(Value::as_str).unwrap_or("");
                write!(out, "${src}$").unwrap();
            }
            "hard_break" => {
                out.push_str("  \n");
            }
            "del" => {
                out.push_str("~~");
                if let Some(ch) = child.get("children").and_then(Value::as_array) {
                    render_markdown_inline(ch, out);
                }
                out.push_str("~~");
            }
            "sup" => {
                out.push('^');
                if let Some(ch) = child.get("children").and_then(Value::as_array) {
                    render_markdown_inline(ch, out);
                }
                out.push('^');
            }
            "sub" => {
                out.push('~');
                if let Some(ch) = child.get("children").and_then(Value::as_array) {
                    render_markdown_inline(ch, out);
                }
                out.push('~');
            }
            "footnote_ref" => {
                let label = child.get("label").and_then(Value::as_str).unwrap_or("");
                write!(out, "[^{label}]").unwrap();
            }
            "task_marker" => {
                let checked = child
                    .get("checked")
                    .and_then(Value::as_bool)
                    .unwrap_or(false);
                if checked {
                    out.push_str("[x] ");
                } else {
                    out.push_str("[ ] ");
                }
            }
            "raw_html" => {
                let html = child.get("html").and_then(Value::as_str).unwrap_or("");
                out.push_str(html);
            }
            "widget" => {
                let name = child.get("name").and_then(Value::as_str).unwrap_or("");
                if let Some(plugin) =
                    crate::plugin::get_plugin(crate::plugin::PluginType::Widget, name)
                {
                    plugin.render_markdown(child, out);
                } else {
                    let ch = widget_children(child);
                    let mut content = String::new();
                    render_markdown_inline(&ch, &mut content);
                    let brace = format_markdown_attrs(Some(name), child);
                    if brace.is_empty() {
                        write!(out, ":[{content}]{{widget}}").unwrap();
                    } else {
                        write!(out, ":[{content}]{brace}").unwrap();
                    }
                }
            }
            _ => {
                let text = child.get("text").and_then(Value::as_str).unwrap_or("");
                let at_line_start = out.is_empty() || out.ends_with('\n');
                out.push_str(&escape_markdown_text(text, at_line_start));
            }
        }
    }
}

pub fn collect_text(children: &[Value]) -> String {
    crate::context::collect_text(children)
}

pub fn slugify_text(s: &str) -> String {
    crate::context::slugify_text(s)
}
