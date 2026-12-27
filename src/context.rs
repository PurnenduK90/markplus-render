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

//! Extracts template context data (such as document TOC) from an AST `v2.0`
//! node array without depending on any external parser crate.

use serde_json::{Value, json};
use std::collections::{HashMap, HashSet};

/// Tracks emitted heading slugs per document to avoid duplicate `#id` anchors.
#[derive(Default)]
pub(crate) struct SlugTracker {
    used: HashSet<String>,
    counts: HashMap<String, usize>,
}

impl SlugTracker {
    pub(crate) fn next_unique(&mut self, base: &str) -> String {
        if base.is_empty() {
            return String::new();
        }
        if self.used.insert(base.to_string()) {
            self.counts.entry(base.to_string()).or_insert(1);
            return base.to_string();
        }
        let next_idx = self.counts.entry(base.to_string()).or_insert(1);
        loop {
            let candidate = format!("{base}-{}", *next_idx);
            *next_idx += 1;
            if self.used.insert(candidate.clone()) {
                return candidate;
            }
        }
    }
}

/// Compute the base slug for a heading node (explicit `id` or slugified inline text).
pub(crate) fn heading_base_slug(node: &Value) -> String {
    let explicit_id = node
        .get("id")
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty());
    if let Some(id) = explicit_id {
        return id.to_string();
    }
    let children = node
        .get("children")
        .and_then(Value::as_array)
        .map_or(&[][..], Vec::as_slice);
    slugify_text(&collect_text(children))
}

/// Extract a table of contents from an AST `v2.0` block array.
///
/// Each entry has `{ level, text, slug }`, preferring explicit `heading.id`
/// when present, falling back to [`slugify_text`], and deduplicating repeated
/// slugs (`foo`, `foo-1`, `foo-2`, ...) consistently with HTML heading `id`s.
pub fn build_toc(ast: &[Value]) -> Vec<Value> {
    let mut toc = Vec::new();
    let mut tracker = SlugTracker::default();
    collect_headings(ast, &mut tracker, &mut toc);
    toc
}

fn collect_headings(nodes: &[Value], tracker: &mut SlugTracker, out: &mut Vec<Value>) {
    for node in nodes {
        if node.get("t").and_then(Value::as_str) == Some("heading") {
            let children = node
                .get("children")
                .and_then(Value::as_array)
                .map_or(&[][..], Vec::as_slice);
            let text = collect_text(children);
            let slug = tracker.next_unique(&heading_base_slug(node));
            let level = node.get("level").and_then(Value::as_u64).unwrap_or(1);
            out.push(json!({ "level": level, "text": text, "slug": slug }));
        }
        // Recurse into blockquotes / directives / lists / footnote_defs that may contain headings
        if let Some(children) = node.get("children").and_then(Value::as_array) {
            collect_headings(children, tracker, out);
        }
        if let Some(items) = node.get("items").and_then(Value::as_array) {
            for item in items {
                if let Some(ch) = item.get("children").and_then(Value::as_array) {
                    collect_headings(ch, tracker, out);
                }
            }
        }
    }
}

/// Collect plain text from an inline `children` array (recursive).
pub fn collect_text(children: &[Value]) -> String {
    let mut out = String::new();
    for child in children {
        // A line break separates words.
        if matches!(child.get("t").and_then(Value::as_str), Some("hard_break"))
            || (child.get("t").and_then(Value::as_str) == Some("widget")
                && child.get("name").and_then(Value::as_str) == Some("br"))
        {
            out.push(' ');
        } else if let Some(t) = child.get("text").and_then(Value::as_str) {
            out.push_str(t);
        } else if let Some(src) = child.get("src").and_then(Value::as_str)
            && child.get("t").and_then(Value::as_str) == Some("math_inline")
        {
            out.push_str(src);
        } else if let Some(ch) = child.get("children").and_then(Value::as_array) {
            out.push_str(&collect_text(ch));
        }
    }
    out
}

/// Convert a string to a URL-safe lowercase slug.
pub fn slugify_text(s: &str) -> String {
    s.chars()
        .map(|c| {
            if c.is_alphanumeric() {
                c.to_ascii_lowercase()
            } else {
                '-'
            }
        })
        .collect::<String>()
        .split('-')
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join("-")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn line_breaks_separate_words_in_heading_text() {
        for br in [
            json!({ "t": "hard_break" }),
            json!({ "t": "widget", "name": "br", "attrs": {}, "children": [] }),
        ] {
            let h = json!({ "t": "heading", "level": 1, "children": [
                { "t": "text", "text": "My" }, br, { "t": "text", "text": "Project" }
            ]});
            assert_eq!(heading_base_slug(&h), "my-project");
        }
    }

    #[test]
    fn slugify_handles_special_chars() {
        assert_eq!(slugify_text("Hello, World! (2026)"), "hello-world-2026");
    }

    #[test]
    fn toc_prefers_explicit_heading_id() {
        let ast = vec![
            json!({
                "t": "heading",
                "level": 1,
                "id": "custom-anchor",
                "children": [{ "t": "text", "text": "Intro " }, { "t": "code_span", "text": "v2" }]
            }),
            json!({
                "t": "directive",
                "name": "section",
                "children": [{
                    "t": "heading",
                    "level": 2,
                    "children": [{ "t": "text", "text": "Nested Heading" }]
                }]
            }),
        ];
        let toc = build_toc(&ast);
        assert_eq!(
            toc,
            vec![
                json!({ "level": 1, "text": "Intro v2", "slug": "custom-anchor" }),
                json!({ "level": 2, "text": "Nested Heading", "slug": "nested-heading" }),
            ]
        );
    }

    #[test]
    fn toc_deduplicates_repeated_heading_slugs() {
        let ast = vec![
            json!({ "t": "heading", "level": 1, "children": [{ "t": "text", "text": "Foo" }] }),
            json!({ "t": "heading", "level": 2, "children": [{ "t": "text", "text": "Foo" }] }),
            json!({ "t": "heading", "level": 3, "children": [{ "t": "text", "text": "Foo" }] }),
        ];
        let toc = build_toc(&ast);
        assert_eq!(
            toc,
            vec![
                json!({ "level": 1, "text": "Foo", "slug": "foo" }),
                json!({ "level": 2, "text": "Foo", "slug": "foo-1" }),
                json!({ "level": 3, "text": "Foo", "slug": "foo-2" }),
            ]
        );
    }
}
