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

//! LaTeX math to MathML, which browsers typeset without a script.
//!
//! `pulldown-latex` does the conversion. Documents are untrusted, so the input
//! is limited first (length, nesting, no macro definitions) and the output is
//! checked against an allowlist of MathML afterwards. Whatever does not pass
//! is shown as source by the caller.

use pulldown_latex::config::{DisplayMode, RenderConfig};
use pulldown_latex::{Parser, Storage, push_mathml};

/// Alignment, spacing and rules for the tables that matrices, cases and
/// aligned equations become. MathML has no attributes for these.
pub(crate) const CSS: &str = "\
math { font-style: normal; }
math mtable { border-collapse: collapse; }
math .menv-alignlike > mtr > mtd { padding-left: 0; padding-right: 0; }
math .menv-alignlike > mtr > mtd:nth-child(odd) { text-align: right; }
math .menv-alignlike > mtr > mtd:nth-child(even), math .menv-cells-left > mtr > mtd, math mtd.cell-left { text-align: left; }
math .menv-cells-right > mtr > mtd, math mtd.cell-right { text-align: right; }
math .menv-align > mtr > mtd:nth-child(2n + 3) { padding-left: 1em; }
math .menv-cases > mtr > mtd:first-child { padding-right: 1em; }
math mtd.menv-left-solid { border-left: 1px solid; }
math mtd.menv-right-solid { border-right: 1px solid; }
math mtd.menv-left-dashed { border-left: 1px dashed; }
math mtd.menv-right-dashed { border-right: 1px dashed; }
";

const MAX_SOURCE_BYTES: usize = 4096;
const MAX_NESTING: usize = 32;
/// Elements open at once in the output.
const MAX_ELEMENTS_OPEN: usize = 128;
/// Commands used as the unbraced argument of another command. The converter
/// recurses for these alone, using about 20 KB of stack each in debug builds.
const MAX_CHAINED: usize = 16;
/// Largest space or size a formula may ask for, in em.
const MAX_EM: f32 = 20.0;
/// Largest negative space, so a formula cannot cover the text around it.
const MAX_NEGATIVE_EM: f32 = 2.0;

/// `src` as a `<math>` element, or `None` if it is empty, is not understood,
/// or asks for something a document may not do.
pub(crate) fn from_latex(src: &str, display: bool) -> Option<String> {
    if src.trim().is_empty() || !source_is_acceptable(src) {
        return None;
    }
    // The converter is not known to panic on what gets this far, but one odd
    // formula must not take the document down.
    let out = std::panic::catch_unwind(|| convert(src, display)).ok()??;
    // The converter leaves the symbols `<` and `&` unescaped.
    let out = out.replace("><</", ">&lt;</").replace(">&</", ">&amp;</");
    is_safe_mathml(&out).then_some(out)
}

fn convert(src: &str, display: bool) -> Option<String> {
    let storage = Storage::new();
    let events = Parser::new(src, &storage)
        .collect::<Result<Vec<_>, _>>()
        .ok()?;
    let config = RenderConfig {
        display_mode: if display {
            DisplayMode::Block
        } else {
            DisplayMode::Inline
        },
        ..RenderConfig::default()
    };
    let mut out = String::new();
    let events = events.into_iter().map(Ok::<_, std::fmt::Error>);
    push_mathml(&mut out, events, config).ok()?;
    Some(out)
}

/// Bounds the converter's work: it slows down on deep nesting, and macros
/// can multiply their input.
fn source_is_acceptable(src: &str) -> bool {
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

/// Whether `out` is well-formed and uses only known MathML elements and
/// attributes, with harmless values.
fn is_safe_mathml(out: &str) -> bool {
    let mut open: Vec<&str> = Vec::new();
    let mut rest = out;
    while let Some(i) = rest.find(['<', '&']) {
        let tail = &rest[i..];
        if tail.starts_with('&') {
            let Some(entity) = ["&lt;", "&gt;", "&amp;", "&quot;", "&#39;", "&#x27;"]
                .iter()
                .find(|e| tail.starts_with(**e))
            else {
                return false;
            };
            rest = &tail[entity.len()..];
            continue;
        }
        let Some(end) = tail.find('>') else {
            return false;
        };
        let tag = &tail[1..end];
        rest = &tail[end + 1..];
        if let Some(name) = tag.strip_prefix('/') {
            if open.pop() != Some(name) {
                return false;
            }
            continue;
        }
        let (tag, closed) = match tag.strip_suffix('/') {
            Some(t) => (t.trim_end(), true),
            None => (tag, false),
        };
        let (name, attrs) = tag.split_once(' ').unwrap_or((tag, ""));
        let known = matches!(
            name,
            "math"
                | "mi"
                | "mn"
                | "mo"
                | "ms"
                | "mtext"
                | "mspace"
                | "mrow"
                | "mfrac"
                | "msqrt"
                | "mroot"
                | "mstyle"
                | "mpadded"
                | "mphantom"
                | "msub"
                | "msup"
                | "msubsup"
                | "munder"
                | "mover"
                | "munderover"
                | "mmultiscripts"
                | "mprescripts"
                | "none"
                | "mtable"
                | "mtr"
                | "mtd"
        );
        if !known || !attributes_are_safe(attrs) {
            return false;
        }
        if !closed {
            open.push(name);
            if open.len() > MAX_ELEMENTS_OPEN {
                return false;
            }
        }
    }
    open.is_empty()
}

/// Checks `name="value" name="value"`.
fn attributes_are_safe(attrs: &str) -> bool {
    let mut rest = attrs.trim();
    while !rest.is_empty() {
        let Some((name, tail)) = rest.split_once("=\"") else {
            return false;
        };
        let Some((value, tail)) = tail.split_once('"') else {
            return false;
        };
        let safe = match name {
            "display" | "displaystyle" | "scriptlevel" | "class" | "mathvariant" | "stretchy"
            | "symmetric" | "largeop" | "movablelimits" | "fence" | "separator" | "form"
            | "accent" | "accentunder" => is_plain(value, "- +"),
            "width" | "height" | "depth" | "voffset" | "lspace" | "rspace" | "linethickness"
            | "minsize" | "maxsize" => is_small_length(value),
            "style" => value.split(';').all(|declaration| {
                let (property, value) = declaration.split_once(':').unwrap_or((declaration, ""));
                match property.trim() {
                    "" => value.is_empty(),
                    "color" | "background-color" | "border-color" => is_plain(value, " #(),.%"),
                    "margin-left" | "height" => is_small_length(value.trim()),
                    _ => false,
                }
            }),
            _ => false,
        };
        if !safe {
            return false;
        }
        rest = tail.trim_start();
    }
    true
}

fn is_plain(value: &str, extra: &str) -> bool {
    value
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || extra.contains(c))
}

fn is_small_length(value: &str) -> bool {
    let split = value
        .find(|c: char| !(c.is_ascii_digit() || matches!(c, '.' | '-' | '+')))
        .unwrap_or(value.len());
    let (number, unit) = value.split_at(split);
    let Ok(number) = number.parse::<f32>() else {
        return false;
    };
    // Roughly, for ordinary text sizes.
    let em = number
        * match unit {
            "" | "em" => 1.0,
            "ex" => 0.5,
            "mu" => 1.0 / 18.0,
            "pt" => 0.1,
            "pc" => 1.2,
            "mm" => 0.28,
            "cm" => 2.8,
            "in" => 7.2,
            "%" => 0.01,
            _ => return false,
        };
    (-MAX_NEGATIVE_EM..=MAX_EM).contains(&em)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ok(src: &str) -> String {
        from_latex(src, false).unwrap_or_else(|| panic!("not converted: {src}"))
    }

    #[test]
    fn everyday_math_converts() {
        for src in [
            r"E = m c^2",
            r"a < b \le c \neq d \& e > f",
            r"\frac{-b \pm \sqrt{b^2 - 4ac}}{2a}",
            r"\int_0^\infty e^{-x^2}\,dx = \frac{\sqrt{\pi}}{2}",
            r"\sum_{i=1}^{n} i \quad \prod_{k} \qquad \lim_{x \to 0} f'(x)",
            r"\begin{pmatrix} 1 & 2 \\ 3 & 4 \end{pmatrix}",
            r"f(x) = \begin{cases} 1 & x > 0 \\ 0 & \text{otherwise} \end{cases}",
            r"\begin{aligned} a &= b \\ c &= d \end{aligned}",
            r"\left( \frac{a}{b} \right)^2 \! \{x\} \hspace{1em}",
            r"\mathbb{R} \mathcal{L} \mathbf{v} \vec{v} \cdot \hat{n} \, \mathrm{d}x",
            r"\textcolor{red}{x} \binom{n}{k} \sqrt[3]{x} \operatorname{sinc}(x)",
            r"\text{speed} = 5\,\mu\text{m}",
        ] {
            let out = ok(src);
            assert!(
                out.starts_with("<math display=\"inline\">") && out.ends_with("</math>"),
                "{out}"
            );
        }
        assert!(
            from_latex("x", true)
                .unwrap()
                .starts_with("<math display=\"block\">")
        );
        assert_eq!(
            ok("x^2"),
            "<math display=\"inline\"><msup><mi>x</mi><mn>2</mn></msup></math>"
        );
    }

    #[test]
    fn text_is_escaped() {
        assert!(ok(r"\text{<script>x</script>}").contains("&lt;script"));
        assert!(ok("a<b").contains("&lt;"));
    }

    #[test]
    fn unsafe_or_unknown_math_is_refused() {
        for src in [
            "",
            "  ",
            r"\frac{a",
            r"\unknown x",
            r"\href{javascript:alert(1)}{x}",
            r#"\char"3C"#,
            r"\charé",
            r"\def\a{xx}\a",
            r"\newcommand{\a}{xx}\a",
            r"\hspace{99999em}x",
            r"\hspace{-50em}x",
            r"\hspace{900cm}x",
        ] {
            assert_eq!(from_latex(src, true), None, "{src}");
        }
    }

    #[test]
    fn hostile_input_is_cheap() {
        let start = std::time::Instant::now();
        for (open, close) in [
            ("{", "}"),
            (r"\frac{", "}{y}"),
            (r"\left(", r"\right)"),
            ("x^{", "}"),
            (r"\sqrt", " x"),
            (r"\hat", " x"),
            (r"\begin{matrix}", r"\end{matrix}"),
        ] {
            for n in [40, 400, 4000] {
                let nested = open.repeat(n) + "x" + &close.repeat(n);
                assert_eq!(from_latex(&nested, true), None, "{open} x{n}");
                let _ = from_latex(&open.repeat(n), true);
            }
        }
        let _ = from_latex(&r"\sqrt".repeat(MAX_SOURCE_BYTES / 5), true);
        assert!(start.elapsed().as_secs() < 5, "{:?}", start.elapsed());
    }

    #[test]
    fn checker_rejects_markup_that_is_not_plain_mathml() {
        for bad in [
            "<math><script></script></math>",
            "<math><mi onclick=\"x\">a</mi></math>",
            "<math><mi><</mi></math>",
            "<math><mi>&</mi></math>",
            "<math><mi>a</math>",
            "<math>",
            "</math>",
            "<math style=\"position: fixed\"></math>",
            "<math style=\"color: url(x:y)\"></math>",
            "<math class=\"a\" href=\"x\"></math>",
            "<math><mspace width=\"NaNem\" /></math>",
        ] {
            assert!(!is_safe_mathml(bad), "{bad}");
        }
    }

    /// Short fragments repeated up to the size limit neither overflow the
    /// stack nor take long.
    #[test]
    fn repeated_fragments_do_not_overflow_the_stack() {
        const PIECES: &[&str] = &[
            "x",
            "1",
            " ",
            "{",
            "}",
            "[",
            "]",
            "^",
            "_",
            "{1}",
            "[1]",
            "{x",
            "\\hat",
            "\\sqrt",
            "\\frac",
            "\\sqrt[",
            "\\mathbf",
            "\\overset",
            "\\binom",
            "\\text",
            "\\left(",
            "\\right)",
            "\\not",
            "\\relax",
            "\\alpha",
            "\\ ",
            "\\,",
            "\n",
            "\\pmod",
            "\\sideset",
            "\\textcolor{red}",
            "\\begin{matrix}",
            "\\end{matrix}",
            "\\displaystyle",
            "\\color{red}",
            "\\operatorname",
            "\\genfrac",
            "\\big",
            "\\limits",
            "\\middle",
            "\\underbrace",
            "\\mathbb",
            "%\n",
            "'",
        ];
        let mut next = random();
        for _ in 0..cases(3_000) {
            let unit: String = (0..1 + next(4))
                .map(|_| PIECES[next(PIECES.len())])
                .collect();
            let src = unit.repeat(MAX_SOURCE_BYTES / unit.len());
            let start = std::time::Instant::now();
            let _ = from_latex(&src, true);
            let took = start.elapsed();
            assert!(took.as_millis() < 2_000, "{took:?} for {unit:?}");
        }
    }

    /// `MARKPLUS_MATH_CASES` overrides the number of random formulas.
    fn cases(default: usize) -> usize {
        std::env::var("MARKPLUS_MATH_CASES")
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(default)
    }

    fn random() -> impl FnMut(usize) -> usize {
        let mut seed = 0x9e37_79b9_7f4a_7c15u64;
        move |n| {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            (seed % n as u64) as usize
        }
    }

    /// Random pieces of LaTeX never panic, and enough of them convert.
    #[test]
    fn random_math_never_panics() {
        const PIECES: &[&str] = &[
            "x",
            "2",
            " ",
            "+",
            "=",
            "<",
            ">",
            "&",
            "\\\\",
            "{",
            "}",
            "^",
            "_",
            "'",
            "(",
            ")",
            "[",
            "]",
            "|",
            "%",
            "~",
            "#1",
            "$",
            "\"",
            "é",
            "\\",
            "\\,",
            "\\!",
            "\\frac",
            "\\sqrt",
            "\\left",
            "\\right",
            "\\left(",
            "\\right)",
            "\\begin{matrix}",
            "\\end{matrix}",
            "\\begin{array}{c|c}",
            "\\end{array}",
            "\\begin{cases}",
            "\\end{cases}",
            "\\begin{align}",
            "\\end{align}",
            "\\text{a}",
            "\\text",
            "\\sum",
            "\\int",
            "\\lim",
            "\\limits",
            "\\not",
            "\\char",
            "\\hspace{1em}",
            "{1",
            "é}",
            "\\kern",
            "\\mkern",
            "\\color",
            "\\hspace",
            "\\color{red}",
            "\\mathbb",
            "\\mathrm{d}",
            "\\operatorname",
            "\\hat",
            "\\overbrace",
            "\\binom",
            "\\middle|",
            "\\hline",
            "\\displaystyle",
            "\\big",
            "\\Bigl(",
            "\\substack",
            "\\genfrac",
            "\\stackrel",
            "\\xrightarrow",
            "\\phantom",
            "\\mathchoice",
            "\\quad",
        ];
        let cases = cases(20_000);
        let mut next = random();
        let mut converted = 0;
        for _ in 0..cases {
            let src: String = (0..1 + next(12))
                .map(|_| PIECES[next(PIECES.len())])
                .collect();
            // Not through `from_latex`, which would hide a panic.
            if source_is_acceptable(&src) {
                converted += usize::from(convert(&src, next(2) == 0).is_some());
            }
        }
        assert!(converted > cases / 100, "{converted}");
    }
}
