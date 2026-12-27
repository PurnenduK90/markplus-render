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
//! `pulldown-latex` does the conversion. Documents are untrusted, so the
//! output is checked against an allowlist of MathML. Whatever does not pass is
//! shown as source by the caller.

use pulldown_latex::config::{DisplayMode, RenderConfig};
use pulldown_latex::event::{ArrayColumn, EnvironmentFlow, Event, Grouping};
use pulldown_latex::push_mathml;

use crate::blocks::latex;

/// Alignment, spacing and rules for the tables that matrices, cases and
/// aligned equations become. MathML has no attributes for these, and Chrome
/// aligns to the right only with `-webkit-right`.
pub(crate) const CSS: &str = "\
math { font-style: normal; }
math mtable { border-collapse: collapse; }
math .menv-alignlike > mtr > mtd { padding-left: 0; padding-right: 0; }
math .menv-alignlike > mtr > mtd:nth-child(odd) { text-align: right; text-align: -webkit-right; }
math .menv-alignlike > mtr > mtd:nth-child(even), math .menv-cells-left > mtr > mtd, math mtd.cell-left { text-align: left; }
math .menv-cells-right > mtr > mtd, math mtd.cell-right { text-align: right; text-align: -webkit-right; }
math .menv-align > mtr > mtd:nth-child(2n + 3) { padding-left: 1em; }
math .menv-cases > mtr > mtd:first-child { padding-right: 1em; }
math mtd.menv-left-solid { border-left: 1px solid; }
math mtd.menv-right-solid { border-right: 1px solid; }
math mtd.menv-left-dashed { border-left: 1px dashed; }
math mtd.menv-right-dashed { border-right: 1px dashed; }
math mtr.menv-hline > mtd { border-top: 1px solid; }
math mtr.menv-hdashline > mtd { border-top: 1px dashed; }
math mtr:not(:has(> mtd:not(:empty))) > mtd { padding: 0; border-left: 0; border-right: 0; }
math .mline-over { border-top: 1px solid; padding-top: 0.1em; }
math .mline-under { border-bottom: 1px solid; padding-bottom: 0.1em; }
";

/// Elements open at once in the output.
const MAX_ELEMENTS_OPEN: usize = 128;
/// Largest space or size a formula may ask for, in em.
const MAX_EM: f32 = 20.0;
/// Largest negative space, so a formula cannot cover the text around it.
const MAX_NEGATIVE_EM: f32 = 2.0;

/// `src` as a `<math>` element, or `None` if it is empty, is not understood,
/// or asks for something a document may not do.
pub(crate) fn from_latex(src: &str, display: bool) -> Option<String> {
    let out = latex::with_events(src, |events| convert(events, display))?;
    // The converter leaves the symbols `<` and `&` unescaped.
    let out = out.replace("><</", ">&lt;</").replace(">&</", ">&amp;</");
    // A space at either end of `\text`.
    let out = out.replace("&nbsp;", "\u{a0}");
    let out = tidy(&out);
    is_safe_mathml(&out).then_some(out)
}

/// Corrects two things in the converter's scripts:
///
/// - the space it writes before `\lim` ends up inside the script, as an
///   extra child, and browsers then show the script on the line;
/// - browsers do not stretch the lines of `\overline` and `\underline`, so
///   those become a border.
fn tidy(math: &str) -> String {
    const SPACE: &str = "<mspace width=\"0.1667em\" />";
    const SCRIPTS: [&str; 6] = ["munderover", "msubsup", "munder", "mover", "msub", "msup"];
    let mut out = String::with_capacity(math.len());
    // Where each open script starts and where its content does.
    let mut open: Vec<(usize, usize)> = Vec::new();
    let mut rest = math;
    while let Some(i) = rest.find('<') {
        out.push_str(&rest[..i]);
        rest = &rest[i..];
        let tag = &rest[..rest.find('>').map_or(rest.len(), |end| end + 1)];
        rest = &rest[tag.len()..];
        let name = tag[1..].trim_start_matches('/');
        let name = &name[..name.find([' ', '>']).unwrap_or(name.len())];
        if tag == SPACE {
            let mut at = out.len();
            for (start, content) in open.iter_mut().rev() {
                if *content != at {
                    break;
                }
                at = *start;
                *start += SPACE.len();
                *content += SPACE.len();
            }
            out.insert_str(at, SPACE);
        } else if !SCRIPTS.contains(&name) {
            out.push_str(tag);
        } else if !tag.starts_with("</") {
            open.push((out.len(), out.len() + tag.len()));
            out.push_str(tag);
        } else {
            let line = match name {
                "mover" if out.ends_with(">‾</mi>") => Some(("mline-over", "<mi")),
                "munder" if out.ends_with(">_</mo>") => Some(("mline-under", "<mo")),
                _ => None,
            };
            if let (Some((start, content)), Some((class, element))) = (open.pop(), line)
                && let Some(end) = out.rfind(element).filter(|end| *end >= content)
            {
                let base = out[content..end].to_string();
                let attributes = out[start + 1 + name.len()..content].to_string();
                out.truncate(start);
                out.push_str(&format!("<mrow class=\"{class}\"{attributes}{base}</mrow>"));
            } else {
                out.push_str(tag);
            }
        }
    }
    out.push_str(rest);
    out
}

fn convert(events: Vec<Event<'_>>, display: bool) -> Option<String> {
    let events = close_ruled_tables(events);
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

/// A rule under the last row of an `array` is the top of one more, empty row,
/// which needs all its cells for the rule to go right across.
fn close_ruled_tables(events: Vec<Event<'_>>) -> Vec<Event<'_>> {
    let mut out = Vec::with_capacity(events.len());
    // The number of columns of each open group, 0 if it is not an `array`.
    let mut columns = Vec::new();
    let mut events = events.into_iter().peekable();
    while let Some(event) = events.next() {
        match &event {
            Event::Begin(Grouping::Array(spec)) => columns.push(
                spec.iter()
                    .filter(|column| matches!(column, ArrayColumn::Column(_)))
                    .count(),
            ),
            Event::Begin(_) => columns.push(0),
            Event::End => {
                columns.pop();
            }
            _ => {}
        }
        let rule = matches!(
            &event,
            Event::EnvironmentFlow(EnvironmentFlow::NewLine { horizontal_lines, .. })
                if !horizontal_lines.is_empty()
        );
        out.push(event);
        if rule && matches!(events.peek(), Some(Event::End)) {
            let missing = columns.last().map_or(0, |n| n.saturating_sub(1));
            out.extend((0..missing).map(|_| Event::EnvironmentFlow(EnvironmentFlow::Alignment)));
        }
    }
    out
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
    fn spaces_and_older_tex() {
        assert!(ok(r"\text{if } x").contains("<mtext>if\u{a0}</mtext>"));
        assert!(ok(r"\text{5\% of}").contains("<mtext>5% of</mtext>"));
        for space in [r"a\ b", "a~b"] {
            assert!(ok(space).contains(r#"<mspace width="0.25em""#), "{space}");
        }
        assert!(ok(r"a\mkern9mu b").contains(r#"<mspace width="0.5em""#));
        assert!(ok(r"{a \over b}").contains("<mfrac>"));
        assert!(ok(r"\mbox{a}").contains("<mtext>a</mtext>"));
        assert!(ok(r"a \\ b").contains("<mtable>"));
    }

    #[test]
    fn scripts_and_lines() {
        let block = |src| from_latex(src, true).unwrap();
        let space = "<mspace width=\"0.1667em\" />";
        assert!(block(r"x \lim_y").contains(&format!("{space}<munder><mi>lim</mi>")));
        assert!(block(r"x \overset{a}{\max_b}").contains("<munder><mi>max</mi>"));
        assert!(block(r"x \sin^2 y").contains(&format!("{space}<msup><mi>sin</mi>")));
        assert_eq!(
            block(r"\overline{A\underline{B}}"),
            concat!(
                r#"<math display="block"><mrow class="mline-over"><mrow><mi>A</mi>"#,
                r#"<mrow class="mline-under"><mrow><mi>B</mi></mrow></mrow></mrow></mrow></math>"#
            )
        );
        // The rule under the table crosses both columns.
        assert!(
            block(r"\begin{array}{lr} a & b \\ \hline \end{array}").ends_with(concat!(
                r#"<mtr class="menv-hline"><mtd class="cell-left"></mtd>"#,
                r#"<mtd class="cell-right"></mtd></mtr></mtable></math>"#
            ))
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
        let _ = from_latex(&r"\sqrt".repeat(latex::MAX_SOURCE_BYTES / 5), true);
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
            let src = unit.repeat(latex::MAX_SOURCE_BYTES / unit.len());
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
            if latex::source_is_acceptable(&src) {
                let display = next(2) == 0;
                let out = latex::parse(&src, &|events| convert(events, display));
                converted += usize::from(out.flatten().is_some());
            }
        }
        assert!(converted > cases / 100, "{converted}");
    }
}
