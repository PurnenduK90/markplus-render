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

//! Custom MiniJinja filters and shared HTML / Typst / Markdown escaping helpers.
//!
//! Registered automatically by [`crate::engine::RenderEngineBuilder`].

use minijinja::{Environment, Error as JinjaError, State};
use std::collections::HashMap;
use std::fmt::Write;

// ---------------------------------------------------------------------------
// Shared escaping helpers
// ---------------------------------------------------------------------------

/// Escape plain text for HTML element bodies and double-quoted attributes.
pub fn escape_html(text: &str) -> String {
    html_escape::encode_double_quoted_attribute(text).into_owned()
}

/// Inspect a URL for dangerous schemes (`javascript:`, `vbscript:`, unsafe `data:`)
/// and return a percent-encoded, HTML-attribute-safe URL (or `""` if blocked).
///
/// Matches CommonMark/cmark `mdurl` percent-encoding: preserves reserved/unreserved
/// URI characters and valid `%XX` escapes while percent-encoding spaces, non-ASCII,
/// quotes, backslashes, and brackets before HTML-escaping.
pub fn sanitize_and_escape_href(url: &str, allow_data_images: bool) -> String {
    if !is_safe_url_scheme(url, allow_data_images) {
        return String::new();
    }
    escape_href(url)
}

/// Check whether `url` has a safe scheme (blocking `javascript:`, `vbscript:`,
/// and unsafe `data:` URIs, including obfuscated control-char/whitespace schemes).
pub fn is_safe_url_scheme(url: &str, allow_data_images: bool) -> bool {
    let mut scheme = String::new();
    let mut found_colon = false;
    let mut rest_idx = url.len();

    for (idx, ch) in url.char_indices() {
        if ch.is_ascii_control() || ch.is_ascii_whitespace() {
            continue;
        }
        if matches!(ch, '/' | '?' | '#') {
            break;
        }
        if ch == ':' {
            found_colon = true;
            rest_idx = idx + 1;
            break;
        }
        scheme.push(ch.to_ascii_lowercase());
    }

    if !found_colon {
        return true;
    }

    match scheme.as_str() {
        "javascript" | "vbscript" => false,
        "data" => {
            if !allow_data_images {
                return false;
            }
            let after_colon: String = url[rest_idx..]
                .chars()
                .filter(|c| !c.is_ascii_control() && !c.is_ascii_whitespace())
                .take(32)
                .map(|c| c.to_ascii_lowercase())
                .collect();
            after_colon.starts_with("image/png;")
                || after_colon.starts_with("image/png,")
                || after_colon.starts_with("image/jpeg;")
                || after_colon.starts_with("image/jpeg,")
                || after_colon.starts_with("image/jpg;")
                || after_colon.starts_with("image/jpg,")
                || after_colon.starts_with("image/gif;")
                || after_colon.starts_with("image/gif,")
                || after_colon.starts_with("image/webp;")
                || after_colon.starts_with("image/webp,")
        }
        _ => true,
    }
}

/// Percent-encode non-URI characters cleanly while preserving valid `%XX` sequences
/// and reserved/unreserved ASCII characters, then HTML-escape for `href`/`src`.
pub fn escape_href(url: &str) -> String {
    const SAFE: &[u8] = b";/?:@&=+$,-_.!~*'()#";
    let mut out = String::with_capacity(url.len());
    let bytes = url.as_bytes();
    let mut i = 0;

    while i < bytes.len() {
        let b = bytes[i];
        if b == b'%'
            && bytes.get(i + 1).is_some_and(u8::is_ascii_hexdigit)
            && bytes.get(i + 2).is_some_and(u8::is_ascii_hexdigit)
        {
            out.push('%');
        } else if b.is_ascii_alphanumeric() || SAFE.contains(&b) {
            out.push(b as char);
        } else {
            write!(out, "%{b:02X}").unwrap();
        }
        i += 1;
    }

    html_escape::encode_double_quoted_attribute(&out).into_owned()
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum LinePrefix {
    Start,
    Digits,
    Body,
}

/// Escape plain text for Typst markup / content blocks (`[...]`).
///
/// Neutralizes Typst syntax characters (`\`, `#`, `*`, `_`, `` ` ``, `$`, `@`,
/// `<`, `>`, `[`, `]`, `~`), comment starters (`//`, `/*`), and line-leading
/// list/heading/term/numbered-list markers (`-`, `+`, `=`, `/`, `1. `) so
/// arbitrary document text never triggers Typst syntax errors or injects markup.
pub fn escape_typst(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let bytes = text.as_bytes();
    let mut prefix = LinePrefix::Start;
    let mut i = 0;

    while i < text.len() {
        let ch = text[i..].chars().next().unwrap();
        let next = bytes.get(i + ch.len_utf8()).copied();

        let escape_char = match ch {
            '\\' | '#' | '*' | '_' | '`' | '$' | '@' | '<' | '>' | '[' | ']' | '~' => true,
            '/' if prefix == LinePrefix::Start || matches!(next, Some(b'/' | b'*')) => true,
            '-' | '+' | '=' if prefix == LinePrefix::Start => true,
            '.' if prefix == LinePrefix::Digits && matches!(next, Some(b' ' | b'\t')) => true,
            _ => false,
        };

        if escape_char {
            out.push('\\');
        }
        out.push(ch);

        if ch == '\n' || (prefix == LinePrefix::Start && matches!(ch, ' ' | '\t' | '\r')) {
            prefix = LinePrefix::Start;
        } else if matches!(prefix, LinePrefix::Start | LinePrefix::Digits) && ch.is_ascii_digit() {
            prefix = LinePrefix::Digits;
        } else {
            prefix = LinePrefix::Body;
        }

        i += ch.len_utf8();
    }

    out
}

/// Escape text for inclusion inside a Typst double-quoted string literal (`"..."`).
pub fn escape_typst_string(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for ch in text.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c => out.push(c),
        }
    }
    out
}

/// Escape plain text for canonical MarkPlus Markdown output so round-trip parsing
/// recovers the exact AST `text` without triggering inline or block syntax.
pub fn escape_markdown_text(text: &str, at_line_start: bool) -> String {
    let mut out = String::with_capacity(text.len());
    let bytes = text.as_bytes();
    let mut prefix = if at_line_start {
        LinePrefix::Start
    } else {
        LinePrefix::Body
    };
    let mut i = 0;

    while i < text.len() {
        let ch = text[i..].chars().next().unwrap();
        let rest = &text[i + ch.len_utf8()..];
        let next = bytes.get(i + ch.len_utf8()).copied();

        let escape_char = match ch {
            '\\' | '*' | '_' | '`' | '[' | ']' | '<' | '~' | '^' | '$' => true,
            '&' => looks_like_html_entity_rest(rest),
            '#' | '-' | '+' | '=' | '>' | ':' if prefix == LinePrefix::Start => true,
            '.' | ')'
                if prefix == LinePrefix::Digits && matches!(next, None | Some(b' ' | b'\t')) =>
            {
                true
            }
            _ => false,
        };

        if escape_char {
            out.push('\\');
        }
        out.push(ch);

        if ch == '\n' || (prefix == LinePrefix::Start && matches!(ch, ' ' | '\t' | '\r')) {
            prefix = LinePrefix::Start;
        } else if matches!(prefix, LinePrefix::Start | LinePrefix::Digits) && ch.is_ascii_digit() {
            prefix = LinePrefix::Digits;
        } else {
            prefix = LinePrefix::Body;
        }

        i += ch.len_utf8();
    }

    out
}

fn looks_like_html_entity_rest(rest: &str) -> bool {
    if let Some(after) = rest.strip_prefix('#') {
        if let Some(hex) = after.strip_prefix(['x', 'X']) {
            let digits = hex.bytes().take_while(u8::is_ascii_hexdigit).count();
            return (1..=6).contains(&digits) && hex.as_bytes().get(digits) == Some(&b';');
        }
        let digits = after.bytes().take_while(u8::is_ascii_digit).count();
        return (1..=7).contains(&digits) && after.as_bytes().get(digits) == Some(&b';');
    }
    let name_len = rest.bytes().take_while(u8::is_ascii_alphanumeric).count();
    (2..=32).contains(&name_len) && rest.as_bytes().get(name_len) == Some(&b';')
}

// ---------------------------------------------------------------------------
// Filter: slugify
// ---------------------------------------------------------------------------

fn filter_slugify(_state: &State, value: String) -> Result<String, JinjaError> {
    let slug = value
        .chars()
        .map(|c| {
            if c.is_alphanumeric() {
                c.to_ascii_lowercase()
            } else {
                '-'
            }
        })
        .collect::<String>()
        .split('-')
        .filter(|p| !p.is_empty())
        .collect::<Vec<_>>()
        .join("-");
    Ok(slug)
}

// ---------------------------------------------------------------------------
// Filter: date_fmt
// ---------------------------------------------------------------------------

fn filter_date_fmt(
    _state: &State,
    value: String,
    kwargs: Option<minijinja::value::Value>,
) -> Result<String, JinjaError> {
    let mut fmt = "%B %d, %Y".to_string();

    if let Some(kw) = kwargs {
        if let Some(args) = kw.downcast_object_ref::<HashMap<String, String>>() {
            if let Some(f) = args.get("format") {
                fmt = f.clone();
            }
        } else if let Ok(f) = kw.get_attr("format")
            && let Some(f_str) = f.as_str()
        {
            fmt = f_str.to_string();
        } else if let Some(f) = kw.as_str() {
            fmt = f.to_string();
        }
    }

    // Attempt ISO 8601 parse (YYYY-MM-DD)
    if value.len() >= 10 {
        let parts: Vec<&str> = value[..10].split('-').collect();
        if parts.len() == 3
            && let (Ok(y), Ok(m), Ok(d)) = (
                parts[0].parse::<i32>(),
                parts[1].parse::<u8>(),
                parts[2].parse::<u8>(),
            )
        {
            let formatted = fmt
                .replace("%Y", &format!("{:04}", y))
                .replace("%m", &format!("{:02}", m))
                .replace("%d", &format!("{:02}", d))
                .replace("%B", month_name(m));
            return Ok(formatted);
        }
    }
    // Pass-through if unparseable
    Ok(value)
}

fn month_name(m: u8) -> &'static str {
    match m {
        1 => "January",
        2 => "February",
        3 => "March",
        4 => "April",
        5 => "May",
        6 => "June",
        7 => "July",
        8 => "August",
        9 => "September",
        10 => "October",
        11 => "November",
        12 => "December",
        _ => "",
    }
}

// ---------------------------------------------------------------------------
// Filter: safe_html / safe_typst / safe_typst_str
// ---------------------------------------------------------------------------

fn filter_safe_html(_state: &State, value: String) -> Result<minijinja::value::Value, JinjaError> {
    let escaped = escape_html(&value)
        .replace('"', "&quot;")
        .replace('\'', "&#39;");
    Ok(minijinja::value::Value::from_safe_string(escaped))
}

fn filter_safe_typst(_state: &State, value: String) -> Result<String, JinjaError> {
    Ok(escape_typst(&value))
}

fn filter_safe_typst_str(_state: &State, value: String) -> Result<String, JinjaError> {
    Ok(escape_typst_string(&value))
}

// ---------------------------------------------------------------------------
// Registration
// ---------------------------------------------------------------------------

pub fn register_filters(env: &mut Environment) {
    env.add_filter("slugify", filter_slugify);
    env.add_filter("date_fmt", filter_date_fmt);
    env.add_filter("safe_html", filter_safe_html);
    env.add_filter("safe_typst", filter_safe_typst);
    env.add_filter("safe_typst_str", filter_safe_typst_str);
}

#[cfg(test)]
mod tests {
    use super::*;
    use minijinja::context;

    #[test]
    fn typst_escaping_neutralizes_special_tokens() {
        assert_eq!(escape_typst("plain text"), "plain text");
        assert_eq!(
            escape_typst("#not-fn *star* _em_ `code` $x$ @ref <lbl> [b] ~ \\"),
            "\\#not-fn \\*star\\* \\_em\\_ \\`code\\` \\$x\\$ \\@ref \\<lbl\\> \\[b\\] \\~ \\\\"
        );
        assert_eq!(
            escape_typst("// comment\n/* block */\r\n= H"),
            "\\// comment\n\\/\\* block \\*/\r\n\\= H"
        );
        assert_eq!(escape_typst("foo - bar / baz"), "foo - bar / baz");
        assert_eq!(
            escape_typst("- item\n  + sub\n1. ordered\n  42. nested\n/ term: def\n1.5 decimal"),
            "\\- item\n  \\+ sub\n1\\. ordered\n  42\\. nested\n\\/ term: def\n1.5 decimal"
        );
    }

    #[test]
    fn typst_string_escaping_escapes_quotes_and_newlines() {
        assert_eq!(
            escape_typst_string("A \"quoted\" \\ path\nline2\r\t!"),
            "A \\\"quoted\\\" \\\\ path\\nline2\\r\\t!"
        );
    }

    #[test]
    fn url_sanitizing_and_percent_encoding_cover_schemes_and_reserved() {
        assert_eq!(
            sanitize_and_escape_href("https://example.com/my url?q=a\"b&c=1", false),
            "https://example.com/my%20url?q=a%22b&amp;c=1"
        );
        assert_eq!(
            sanitize_and_escape_href("foo%20b\u{00E4}", false),
            "foo%20b%C3%A4"
        );
        assert_eq!(sanitize_and_escape_href("javascript:alert(1)", false), "");
        assert_eq!(
            sanitize_and_escape_href(" java\tscript:alert(1)", false),
            ""
        );
        assert_eq!(sanitize_and_escape_href("VBSCRIPT:msgbox", true), "");
        assert_eq!(
            sanitize_and_escape_href("data:text/html,<script>", true),
            ""
        );
        assert_eq!(
            sanitize_and_escape_href("data:image/svg+xml,<svg/>", true),
            ""
        );
        assert_eq!(
            sanitize_and_escape_href("data:image/png;base64,AAAA", false),
            ""
        );
        assert_eq!(
            sanitize_and_escape_href("data:image/png;base64,AAAA", true),
            "data:image/png;base64,AAAA"
        );
    }

    #[test]
    fn markdown_escaping_protects_inline_entities_and_line_starts() {
        assert_eq!(
            escape_markdown_text("*not em* &#35; &amp; a & b [x] `c` ~s~ ^p^ $m$", false),
            "\\*not em\\* \\&#35; \\&amp; a & b \\[x\\] \\`c\\` \\~s\\~ \\^p\\^ \\$m\\$"
        );
        assert_eq!(
            escape_markdown_text("# H\n- li\n1. ord\n> q\n: def\n1.5", true),
            "\\# H\n\\- li\n1\\. ord\n\\> q\n\\: def\n1.5"
        );
    }

    #[test]
    fn template_filters_cover_slug_dates_and_safe_helpers() {
        let mut env = Environment::new();
        register_filters(&mut env);
        env.add_template("all.html", "{{ raw | safe_html }}")
            .unwrap();
        env.add_template(
            "all.typ",
            "{{ title | slugify }}|{{ d1 | date_fmt }}|{{ d2 | date_fmt('%Y/%m/%d') }}|{{ d3 | date_fmt(format='%B') }}|{{ bad | date_fmt }}|{{ typ | safe_typst }}|{{ typ | safe_typst_str }}",
        )
        .unwrap();

        let html_out = env
            .get_template("all.html")
            .unwrap()
            .render(context! { raw => "<a \"b\" 'c'>" })
            .unwrap();
        assert_eq!(html_out, "&lt;a &quot;b&quot; &#39;c&#39;&gt;");

        let typ_out = env
            .get_template("all.typ")
            .unwrap()
            .render(context! {
                title => "Hello, World! v2",
                d1 => "2026-01-05",
                d2 => "2026-12-31",
                d3 => "2026-07-04",
                bad => "n/a",
                typ => "#tag \"q\""
            })
            .unwrap();
        assert_eq!(
            typ_out,
            "hello-world-v2|January 05, 2026|2026/12/31|July|n/a|\\#tag \"q\"|#tag \\\"q\\\""
        );
        for (m, name) in [
            (1, "January"),
            (2, "February"),
            (3, "March"),
            (4, "April"),
            (5, "May"),
            (6, "June"),
            (7, "July"),
            (8, "August"),
            (9, "September"),
            (10, "October"),
            (11, "November"),
            (12, "December"),
            (13, ""),
        ] {
            assert_eq!(month_name(m), name);
        }
    }
}
