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

//! Reads LaTeX math for both outputs, so that a formula which works in HTML
//! also works in PDF.
//!
//! `pulldown-latex` does the parsing. Documents are untrusted, so the source
//! is limited first (length, nesting, no macro definitions). What cannot be
//! parsed is shown as source by the caller.

use std::borrow::Cow;

use pulldown_latex::event::{Content, Dimension, DimensionUnit, Event};
use pulldown_latex::{Parser, Storage};

pub(crate) const MAX_SOURCE_BYTES: usize = 4096;
const MAX_NESTING: usize = 32;
/// Commands used as the unbraced argument of another command. The parser
/// recurses for these alone, using about 20 KB of stack each in debug builds.
const MAX_CHAINED: usize = 16;

/// Parses `src` and passes its events to `f`. `None` if `src` is empty, over
/// a limit or not understood, or if `f` returns `None` or panics.
pub(crate) fn with_events<R>(
    src: &str,
    f: impl Fn(Vec<Event<'_>>) -> Option<R> + std::panic::RefUnwindSafe,
) -> Option<R> {
    if src.trim().is_empty() {
        return None;
    }
    let src = modernize(src);
    // A line break outside any environment stacks centred lines.
    let stacked = src
        .contains("\\\\")
        .then(|| format!("\\begin{{gathered}}{src}\\end{{gathered}}"));
    [Some(src.as_ref()), stacked.as_deref()]
        .into_iter()
        .flatten()
        .filter(|src| source_is_acceptable(src))
        // The parser is not known to panic on what gets this far, but one odd
        // formula must not take the document down.
        .find_map(|src| std::panic::catch_unwind(|| parse(src, &f)).ok()?)
        .flatten()
}

/// The outer `Option` is `None` if `src` does not parse.
pub(crate) fn parse<R>(src: &str, f: &impl Fn(Vec<Event<'_>>) -> Option<R>) -> Option<Option<R>> {
    let storage = Storage::new();
    let events = Parser::new(src, &storage)
        .collect::<Result<Vec<_>, _>>()
        .ok()?;
    let texts: Vec<Cow<'_, str>> = events
        .iter()
        .map(|event| match event {
            Event::Content(Content::Text(text)) => unescape_text(text),
            _ => Cow::Borrowed(""),
        })
        .collect();
    let events = events
        .iter()
        .zip(&texts)
        .map(|(event, text)| match event {
            // How the parser reports `~` and `\ `.
            Event::Content(Content::Text("&nbsp;")) => Event::Space {
                width: Some(Dimension::new(0.25, DimensionUnit::Em)),
                height: None,
                depth: None,
            },
            Event::Content(Content::Text(_)) => Event::Content(Content::Text(text.as_ref())),
            Event::Space {
                width,
                height,
                depth,
            } => Event::Space {
                width: width.map(mu_to_em),
                height: height.map(mu_to_em),
                depth: depth.map(mu_to_em),
            },
            event => event.clone(),
        })
        .collect();
    Some(f(events))
}

fn mu_to_em(dimension: Dimension) -> Dimension {
    match dimension.unit {
        DimensionUnit::Mu => Dimension::new(dimension.value / 18.0, DimensionUnit::Em),
        _ => dimension,
    }
}

/// `\%`, `\$` and the like in the argument of `\text`.
fn unescape_text(text: &str) -> Cow<'_, str> {
    if !text.contains('\\') {
        return Cow::Borrowed(text);
    }
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        match chars.peek() {
            Some(&next) if c == '\\' && "$%&#_{} ".contains(next) => {
                out.push(next);
                chars.next();
            }
            _ => out.push(c),
        }
    }
    Cow::Owned(out)
}

/// Rewrites plain TeX the parser does not know: `{a \over b}` as
/// `{\frac{a}{b}}`, and `\mbox` as `\text`.
fn modernize(src: &str) -> Cow<'_, str> {
    if !src.contains("\\over") && !src.contains("\\mbox") {
        return Cow::Borrowed(src);
    }
    let mut out = String::with_capacity(src.len() + 16);
    // For each open group: where its content starts in `out`, and whether an
    // `\over` in it still needs its closing brace.
    let mut groups = vec![(0, false)];
    let mut rest = src;
    while let Some(i) = rest.find(['\\', '{', '}']) {
        out.push_str(&rest[..i]);
        let after = &rest[i + 1..];
        match rest.as_bytes()[i] {
            b'{' => {
                out.push('{');
                groups.push((out.len(), false));
                rest = after;
            }
            b'}' => {
                if groups.len() > 1
                    && let Some((_, true)) = groups.pop()
                {
                    out.push('}');
                }
                out.push('}');
                rest = after;
            }
            _ => {
                let len = after
                    .find(|c: char| !c.is_ascii_alphabetic())
                    .unwrap_or(after.len());
                match (&after[..len], groups.last_mut()) {
                    ("over", Some((start, over @ false))) => {
                        out.insert_str(*start, "\\frac{");
                        out.push_str("}{");
                        *over = true;
                        rest = &after[len..];
                    }
                    ("mbox", _) => {
                        out.push_str("\\text");
                        rest = &after[len..];
                    }
                    (name, _) => {
                        // `\{`, `\}` and `\\` do not open or close a group.
                        let len = match name {
                            "" => after.chars().next().map_or(0, char::len_utf8),
                            name => name.len(),
                        };
                        out.push('\\');
                        out.push_str(&after[..len]);
                        rest = &after[len..];
                    }
                }
            }
        }
    }
    out.push_str(rest);
    if groups.len() == 1 && groups[0].1 {
        out.push('}');
    }
    Cow::Owned(out)
}

/// Bounds the parser's work: it slows down on deep nesting, and macros
/// can multiply their input.
pub(crate) fn source_is_acceptable(src: &str) -> bool {
    if src.len() > MAX_SOURCE_BYTES {
        return false;
    }
    let mut depth = 0usize;
    let mut chained = 0usize;
    let mut rest = src;
    while let Some(i) = rest.find(['\\', '{', '}', '%']) {
        let after = &rest[i + 1..];
        match rest.as_bytes()[i] {
            b'{' => depth += 1,
            b'}' => depth = depth.saturating_sub(1),
            // A comment could hide a chain of commands.
            b'%' => return false,
            _ => {
                let len = after
                    .find(|c: char| !c.is_ascii_alphabetic())
                    .unwrap_or(after.len());
                match &after[..len] {
                    // `\{`, `\\`, `\,`: skip the character.
                    "" => {
                        let skip = after.chars().next().map_or(0, char::len_utf8);
                        rest = &after[skip..];
                        continue;
                    }
                    "left" | "begin" => depth += 1,
                    "right" | "end" => depth = depth.saturating_sub(1),
                    // `\char` can panic in the converter; the others define macros.
                    "char" | "def" | "gdef" | "edef" | "xdef" | "let" | "futurelet"
                    | "newcommand" | "renewcommand" | "providecommand" => return false,
                    name => chained += usize::from(chains(arity(name), &after[len..])),
                }
                rest = &after[len..];
                if depth > MAX_NESTING || chained > MAX_CHAINED {
                    return false;
                }
                continue;
            }
        }
        if depth > MAX_NESTING {
            return false;
        }
        rest = after;
    }
    true
}

/// How many arguments a command takes, for the commands whose unbraced
/// argument may be another command. Every command `pulldown-latex` 0.8 knows
/// was tried; check again when updating it.
fn arity(name: &str) -> usize {
    match name {
        "sideset" => 3,
        "binom" | "cfrac" | "dbinom" | "dfrac" | "frac" | "overset" | "stackrel" | "tbinom"
        | "textcolor" | "tfrac" | "underset" => 2,
        "Overrightarrow" | "acute" | "bar" | "boldsymbol" | "breve" | "cancel" | "check"
        | "ddot" | "dot" | "grave" | "hat" | "mathring" | "not" | "pmod" | "relax" | "sqrt"
        | "tilde" | "vec" | "widecheck" | "widehat" | "wideparen" | "widetilde" | "xleftarrow"
        | "xrightarrow" => 1,
        _ if name.starts_with("math")
            || name.starts_with("sym")
            || name.starts_with("over")
            || name.starts_with("under") =>
        {
            1
        }
        _ => 0,
    }
}

/// Whether one of the `arguments` at the start of `rest` is a command without
/// braces around it, so that the converter may recurse. The only argument of a
/// command can safely be a symbol (`\bar\psi`). Among several, any command
/// counts: it may take what follows as its own arguments, hiding where the
/// next of ours starts.
fn chains(arguments: usize, mut rest: &str) -> bool {
    for _ in 0..arguments {
        rest = rest.trim_start();
        if let Some(optional) = rest.strip_prefix('[') {
            let (inside, after) = optional.split_once(']').unwrap_or((optional, ""));
            if inside.contains(['\\', '[']) {
                return true;
            }
            rest = after.trim_start();
        }
        let mut chars = rest.chars();
        match chars.next() {
            Some('\\') => {
                let after = chars.as_str();
                let len = after
                    .find(|c: char| !c.is_ascii_alphabetic())
                    .unwrap_or(after.len());
                return arguments > 1 || arity(&after[..len]) > 0;
            }
            Some('{') => {
                let mut depth = 1;
                let mut escaped = false;
                let end = chars.as_str().find(|c| {
                    match c {
                        _ if escaped => escaped = false,
                        '\\' => escaped = true,
                        '{' => depth += 1,
                        '}' => depth -= 1,
                        _ => {}
                    }
                    depth == 0
                });
                rest = end.map_or("", |i| &chars.as_str()[i + 1..]);
            }
            Some(_) => rest = chars.as_str(),
            None => return false,
        }
    }
    false
}
