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
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::fmt::Write;

use crate::blocks::RenderBlock;
use crate::blocks::attrs::{is_safe_typst_label, sanitize_class_token};
use crate::context::SlugTracker;
use crate::filters::{escape_html, escape_typst};

pub struct FootnoteDefRenderer;

// ---------------------------------------------------------------------------
// Document-scoped HTML state (unique heading & footnote IDs)
// ---------------------------------------------------------------------------

#[derive(Default)]
struct HtmlDocumentState {
    headings: SlugTracker,
    fn_slugs: HashMap<String, String>,
    fn_slug_tracker: SlugTracker,
    fn_def_tracker: SlugTracker,
    fn_ref_tracker: SlugTracker,
}

impl HtmlDocumentState {
    fn from_ast(ast: &[Value]) -> Self {
        let mut state = Self::default();
        state.scan_footnotes(ast, true);
        state.scan_footnotes(ast, false);
        state
    }

    fn scan_footnotes(&mut self, nodes: &[Value], defs_pass: bool) {
        for node in nodes {
            let t = node.get("t").and_then(Value::as_str).unwrap_or("");
            if ((defs_pass && t == "footnote_def") || (!defs_pass && t == "footnote_ref"))
                && let Some(label) = node.get("label").and_then(Value::as_str)
            {
                self.register_fn_label(label);
            }
            if let Some(children) = node.get("children").and_then(Value::as_array) {
                self.scan_footnotes(children, defs_pass);
            }
            if let Some(items) = node.get("items").and_then(Value::as_array) {
                self.scan_footnotes(items, defs_pass);
            }
            if let Some(headers) = node.get("headers").and_then(Value::as_array) {
                self.scan_footnotes(headers, defs_pass);
            }
            if let Some(rows) = node.get("rows").and_then(Value::as_array) {
                for row in rows {
                    if let Some(cells) = row.as_array() {
                        self.scan_footnotes(cells, defs_pass);
                    }
                }
            }
        }
    }

    fn register_fn_label(&mut self, label: &str) -> String {
        if let Some(existing) = self.fn_slugs.get(label) {
            return existing.clone();
        }
        let sanitized = sanitize_class_token(label);
        let base = if sanitized.is_empty() {
            "fn".to_string()
        } else {
            sanitized
        };
        let unique = self.fn_slug_tracker.next_unique(&base);
        self.fn_slugs.insert(label.to_string(), unique.clone());
        unique
    }
}

thread_local! {
    static HTML_DOC_STATE: RefCell<Vec<HtmlDocumentState>> = const { RefCell::new(Vec::new()) };
}

struct HtmlScopeGuard;

impl Drop for HtmlScopeGuard {
    fn drop(&mut self) {
        HTML_DOC_STATE.with(|cell| {
            let _ = cell.borrow_mut().pop();
        });
    }
}

pub(crate) fn with_html_document_scope<R>(ast: &[Value], f: impl FnOnce() -> R) -> R {
    let state = HtmlDocumentState::from_ast(ast);
    HTML_DOC_STATE.with(|cell| cell.borrow_mut().push(state));
    let _guard = HtmlScopeGuard;
    f()
}

pub(crate) fn alloc_html_heading_id(base: &str) -> String {
    if base.is_empty() {
        return String::new();
    }
    HTML_DOC_STATE.with(|cell| {
        let mut stack = cell.borrow_mut();
        if let Some(state) = stack.last_mut() {
            state.headings.next_unique(base)
        } else {
            base.to_string()
        }
    })
}

pub(crate) fn alloc_html_footnote_ref(label: &str) -> (String, String) {
    HTML_DOC_STATE.with(|cell| {
        let mut stack = cell.borrow_mut();
        if let Some(state) = stack.last_mut() {
            let target = state.register_fn_label(label);
            let ref_id = state.fn_ref_tracker.next_unique(&format!("fnref-{target}"));
            (format!("fn-{target}"), ref_id)
        } else {
            let safe = sanitize_class_token(label);
            (format!("fn-{safe}"), format!("fnref-{safe}"))
        }
    })
}

pub(crate) fn alloc_html_footnote_def(label: &str) -> String {
    HTML_DOC_STATE.with(|cell| {
        let mut stack = cell.borrow_mut();
        if let Some(state) = stack.last_mut() {
            let target = state.register_fn_label(label);
            state.fn_def_tracker.next_unique(&format!("fn-{target}"))
        } else {
            format!("fn-{}", sanitize_class_token(label))
        }
    })
}

// ---------------------------------------------------------------------------
// Document-scoped Typst state (footnotes + valid cross-ref labels)
// ---------------------------------------------------------------------------

struct TypstFootnoteEntry {
    children: Vec<Value>,
    typst_label: String,
    emitted: bool,
}

#[derive(Default)]
struct TypstDocumentState {
    footnotes: HashMap<String, TypstFootnoteEntry>,
    available_labels: HashSet<String>,
    emitted_labels: HashSet<String>,
}

thread_local! {
    static TYPST_DOC_STATE: RefCell<Vec<TypstDocumentState>> = const { RefCell::new(Vec::new()) };
}

struct TypstScopeGuard;

impl Drop for TypstScopeGuard {
    fn drop(&mut self) {
        TYPST_DOC_STATE.with(|cell| {
            let _ = cell.borrow_mut().pop();
        });
    }
}

/// Collect `footnote_def` definitions and valid `<label>` targets across `ast`
/// so `footnote_ref` resolves to inline `#footnote[...]` and internal `#fragment`
/// links only emit `#link(<fragment>)` when the target exists in this document.
pub(crate) fn with_typst_footnotes<R>(ast: &[Value], f: impl FnOnce() -> R) -> R {
    let mut state = TypstDocumentState::default();
    let mut idx = 0usize;
    collect_typst_metadata(ast, &mut state, &mut idx);
    TYPST_DOC_STATE.with(|cell| cell.borrow_mut().push(state));
    let _guard = TypstScopeGuard;
    f()
}

fn collect_typst_metadata(nodes: &[Value], state: &mut TypstDocumentState, idx: &mut usize) {
    for node in nodes {
        let t = node.get("t").and_then(Value::as_str).unwrap_or("");
        if matches!(t, "heading" | "directive" | "image")
            && let Some(id) = node
                .get("id")
                .and_then(Value::as_str)
                .filter(|s| is_safe_typst_label(s))
        {
            state.available_labels.insert(id.to_string());
        }
        if t == "footnote_def" {
            let label = node.get("label").and_then(Value::as_str).unwrap_or("");
            if !label.is_empty() && !state.footnotes.contains_key(label) {
                *idx += 1;
                let children = node
                    .get("children")
                    .and_then(Value::as_array)
                    .cloned()
                    .unwrap_or_default();
                state.footnotes.insert(
                    label.to_string(),
                    TypstFootnoteEntry {
                        children,
                        typst_label: format!("mp-fn-{}", *idx),
                        emitted: false,
                    },
                );
            }
        }
        if let Some(children) = node.get("children").and_then(Value::as_array) {
            collect_typst_metadata(children, state, idx);
        }
        if let Some(items) = node.get("items").and_then(Value::as_array) {
            collect_typst_metadata(items, state, idx);
        }
        if let Some(headers) = node.get("headers").and_then(Value::as_array) {
            collect_typst_metadata(headers, state, idx);
        }
        if let Some(rows) = node.get("rows").and_then(Value::as_array) {
            for row in rows {
                if let Some(cells) = row.as_array() {
                    collect_typst_metadata(cells, state, idx);
                }
            }
        }
    }
}

pub(crate) fn has_typst_label(label: &str) -> bool {
    TYPST_DOC_STATE.with(|cell| {
        let stack = cell.borrow();
        stack
            .last()
            .is_some_and(|s| s.available_labels.contains(label))
    })
}

pub(crate) fn claim_typst_label(label: &str) -> bool {
    if !is_safe_typst_label(label) {
        return false;
    }
    TYPST_DOC_STATE.with(|cell| {
        let mut stack = cell.borrow_mut();
        match stack.last_mut() {
            Some(state) => state.emitted_labels.insert(label.to_string()),
            None => true,
        }
    })
}

/// Resolve a `footnote_ref` label into an inline Typst `#footnote[...]` (or cross-ref).
/// Returns `true` if a matching `footnote_def` was resolved in the active document scope.
pub(crate) fn resolve_typst_footnote_ref(label: &str, out: &mut String) -> bool {
    let resolved: Option<(bool, String, Vec<Value>)> = TYPST_DOC_STATE.with(|cell| {
        let mut stack = cell.borrow_mut();
        let state = stack.last_mut()?;
        let entry = state.footnotes.get_mut(label)?;
        if entry.emitted {
            Some((true, entry.typst_label.clone(), Vec::new()))
        } else {
            entry.emitted = true;
            Some((false, entry.typst_label.clone(), entry.children.clone()))
        }
    });

    let Some((already_emitted, typst_label, children)) = resolved else {
        return false;
    };

    if already_emitted {
        write!(out, "#footnote(<{typst_label}>)").unwrap();
    } else {
        let mut body = String::new();
        for child in &children {
            crate::blocks::render_typst_node(child, &mut body);
        }
        let trimmed = body.trim();
        write!(out, "#footnote[{trimmed}]<{typst_label}>").unwrap();
    }
    true
}

fn has_active_footnote_scope() -> bool {
    TYPST_DOC_STATE.with(|cell| !cell.borrow().is_empty())
}

impl RenderBlock for FootnoteDefRenderer {
    fn render_html(node: &Value, out: &mut String) {
        let label = node.get("label").and_then(Value::as_str).unwrap_or("");
        let fn_id = alloc_html_footnote_def(label);
        let safe_lbl = escape_html(label);
        let children = node
            .get("children")
            .and_then(Value::as_array)
            .map(Vec::as_slice)
            .unwrap_or(&[]);

        writeln!(out, "<div class=\"footnote-def\" id=\"{fn_id}\">").unwrap();
        writeln!(out, "  <sup>{safe_lbl}</sup>").unwrap();

        for child in children {
            crate::blocks::render_html_node(child, out);
        }

        out.push_str("</div>\n");
    }

    fn render_typst(node: &Value, out: &mut String) {
        if has_active_footnote_scope() {
            // Resolved inline at `footnote_ref` sites inside `render_typst_document`.
            return;
        }
        // Standalone fallback when called directly outside document scope:
        let label = node.get("label").and_then(Value::as_str).unwrap_or("");
        let children = node
            .get("children")
            .and_then(Value::as_array)
            .map(Vec::as_slice)
            .unwrap_or(&[]);
        let mut body = String::new();
        for child in children {
            crate::blocks::render_typst_node(child, &mut body);
        }
        let trimmed = body.trim();
        if !trimmed.is_empty() || !label.is_empty() {
            writeln!(
                out,
                "#block(inset: 4pt)[*{}:* {trimmed}]",
                escape_typst(label)
            )
            .unwrap();
            out.push('\n');
        }
    }

    fn render_markdown(node: &Value, out: &mut String) {
        let label = node.get("label").and_then(Value::as_str).unwrap_or("");
        write!(out, "[^{}]: ", label).unwrap();

        let mut inner = String::new();
        if let Some(children) = node.get("children").and_then(Value::as_array) {
            for child in children {
                crate::blocks::render_markdown_node(child, &mut inner);
            }
        }

        let mut first = true;
        for line in inner.trim_end().lines() {
            if !first {
                out.push_str("    ");
            }
            out.push_str(line);
            out.push('\n');
            first = false;
        }
        if first {
            out.push('\n');
        }
        out.push('\n');
    }
}
