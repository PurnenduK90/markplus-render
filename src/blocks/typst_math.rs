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

//! LaTeX math to Typst math, for Typst and PDF output.
//!
//! [`latex`] reads the formula. This module writes the Typst: punctuation is
//! always escaped (`\(`, `\,`) and text is always a string, so a formula can
//! only produce the calls written here, never code of its own.

use std::fmt::Write;

use pulldown_latex::event::{
    ArrayColumn, ColorTarget, ColumnAlignment, Content, DelimiterSize, DelimiterType, Dimension,
    DimensionUnit, EnvironmentFlow, Event, Font, Grouping, ScriptPosition, ScriptType, StateChange,
    Style, Visual,
};

use crate::blocks::latex;
use crate::filters::escape_typst_string;

/// Calls nested in the output. Typst has a limit of its own, and reaching
/// that one would fail the whole document.
const MAX_DEPTH: usize = 128;
/// Largest space a formula may ask for, and largest negative space, in em.
const MAX_EM: f32 = 20.0;
const MAX_NEGATIVE_EM: f32 = 2.0;

/// Operators for which Typst writes scripts below and above by itself.
const LIMIT_OPERATORS: [&str; 7] = ["det", "gcd", "inf", "lim", "max", "min", "sup"];
/// The other operators Typst knows by name.
const OPERATORS: [&str; 24] = [
    "arccos", "arcsin", "arctan", "arg", "cos", "cosh", "cot", "coth", "csc", "deg", "dim", "exp",
    "hom", "ker", "lg", "ln", "log", "mod", "sec", "sin", "sinc", "sinh", "tan", "tanh",
];

/// `src` as the inside of `$…$`, or `None` if it cannot be translated.
pub(crate) fn from_latex(src: &str) -> Option<String> {
    latex::with_events(src, |events| {
        let mut writer = Writer {
            events: &events,
            pos: 0,
            depth: 0,
            left_right: 0,
        };
        let out = writer.sequence(None)?;
        (writer.pos == events.len()).then_some(out)
    })
}

/// Part of a formula in Typst syntax.
struct Piece {
    math: String,
    kind: Kind,
}

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    /// One symbol, number or call: `_` and `^` can follow it directly.
    Atom,
    /// Text in quotes. Typst shows a space written next to it.
    Text,
    /// Anything else.
    Other,
}

impl Piece {
    fn atom(math: impl Into<String>) -> Self {
        Self {
            math: math.into(),
            kind: Kind::Atom,
        }
    }

    fn other(math: impl Into<String>) -> Self {
        Self {
            math: math.into(),
            kind: Kind::Other,
        }
    }

    fn is_empty(&self) -> bool {
        self.math == EMPTY
    }
}

/// An element that takes no space, where Typst needs one.
const EMPTY: &str = "\"\"";

struct Writer<'a> {
    events: &'a [Event<'a>],
    pos: usize,
    depth: usize,
    /// Open `\left…\right` pairs.
    left_right: usize,
}

impl<'a> Writer<'a> {
    fn peek(&self) -> Option<&'a Event<'a>> {
        self.events.get(self.pos)
    }

    fn next(&mut self) -> Option<&'a Event<'a>> {
        let event = self.events.get(self.pos)?;
        self.pos += 1;
        Some(event)
    }

    /// Everything up to the end of the group or table cell, or of the formula.
    fn sequence(&mut self, mut font: Option<Font>) -> Option<String> {
        self.depth += 1;
        if self.depth > MAX_DEPTH {
            return None;
        }
        let mut pieces: Vec<Piece> = Vec::new();
        while let Some(event) = self.peek() {
            match event {
                Event::End | Event::EnvironmentFlow(_) => break,
                Event::StateChange(change) => {
                    self.pos += 1;
                    let call = match change {
                        StateChange::Font(new) => {
                            font = *new;
                            continue;
                        }
                        StateChange::Style(style) => match style {
                            Style::Display => "display(".to_string(),
                            Style::Text => "inline(".to_string(),
                            Style::Script => "script(".to_string(),
                            Style::ScriptScript => "sscript(".to_string(),
                        },
                        StateChange::Color(change) => {
                            // Frames and backgrounds are left out.
                            if change.target != ColorTarget::Text {
                                continue;
                            }
                            let (r, g, b) = change.color;
                            format!("text(fill: #rgb({r}, {g}, {b}), ")
                        }
                    };
                    // Applies to the rest of the group.
                    let rest = self.sequence(font)?;
                    pieces.push(Piece::other(format!("{call}{rest})")));
                    break;
                }
                _ => {
                    if self.prime(&mut pieces, font)? {
                        continue;
                    }
                    let piece = match self.letters(font) {
                        Some(letters) => letters,
                        None => self.element(font)?,
                    };
                    pieces.push(piece);
                }
            }
        }
        self.depth -= 1;
        Some(join(&pieces))
    }

    /// A prime, with its scripts, goes on the element before it: `f'_1`.
    fn prime(&mut self, pieces: &mut Vec<Piece>, font: Option<Font>) -> Option<bool> {
        let (script, base) = match self.peek() {
            Some(Event::Script {
                ty,
                position: ScriptPosition::Right,
            }) => (Some(*ty), self.events.get(self.pos + 1)),
            event => (None, event),
        };
        let Some(Event::Content(Content::Ordinary { content: '′', .. })) = base else {
            return Some(false);
        };
        self.pos += 1 + usize::from(script.is_some());
        let mut primes = "'".to_string();
        if let Some(ty) = script {
            let (sub, sup) = self.scripts(ty, font)?;
            primes.push_str(&attachments(sub.as_deref(), sup.as_deref()));
        }
        match pieces.last_mut() {
            Some(last) if last.kind == Kind::Atom && !last.math.contains(['_', '^']) => {
                last.math.push_str(&primes);
            }
            _ => pieces.push(Piece::atom(format!("{EMPTY}{primes}"))),
        }
        Some(true)
    }

    /// Letters and digits in the same font, as one call: `upright(m a x)`.
    fn letters(&mut self, font: Option<Font>) -> Option<Piece> {
        let font = font?;
        let start = self.pos;
        let mut letters = Vec::new();
        while let Some(Event::Content(
            content @ (Content::Ordinary {
                stretchy: false, ..
            }
            | Content::Number(_)),
        )) = self.peek()
        {
            if matches!(content, Content::Ordinary { content: '′', .. }) {
                break;
            }
            letters.push(self.content(*content, None)?);
            self.pos += 1;
        }
        if letters.is_empty() {
            self.pos = start;
            return None;
        }
        Some(Piece::atom(in_font(font, &join(&letters))))
    }

    /// One element: a symbol, a group, a fraction, something with scripts.
    fn element(&mut self, font: Option<Font>) -> Option<Piece> {
        self.depth += 1;
        if self.depth > MAX_DEPTH {
            return None;
        }
        let piece = match self.next()? {
            Event::Content(content) => self.content(*content, font)?,
            Event::Begin(grouping) => self.group(grouping, font)?,
            Event::Visual(visual) => self.visual(*visual, font)?,
            Event::Script { ty, position } => self.script(*ty, *position, font)?,
            Event::Space { width, .. } => match width {
                Some(width) => Piece::other(space(*width)?),
                None => Piece::other(EMPTY),
            },
            // As the argument of a command, a change applies to nothing.
            Event::StateChange(_) => Piece::other(EMPTY),
            Event::End | Event::EnvironmentFlow(_) => return None,
        };
        self.depth -= 1;
        Some(piece)
    }

    fn content(&mut self, content: Content<'_>, font: Option<Font>) -> Option<Piece> {
        Some(match content {
            Content::Text(text) => {
                let quoted = quote(text);
                match font {
                    Some(font) if !text.is_empty() => Piece {
                        math: in_font(font, &quoted),
                        kind: Kind::Text,
                    },
                    _ => Piece {
                        math: quoted,
                        kind: Kind::Text,
                    },
                }
            }
            Content::Number(number) => {
                let digits = number.starts_with(|c: char| c.is_ascii_digit())
                    && number.ends_with(|c: char| c.is_ascii_digit())
                    && number.chars().all(|c| c.is_ascii_digit() || c == '.')
                    && number.matches('.').count() < 2;
                let piece = if digits {
                    Piece::atom(number)
                } else {
                    Piece {
                        math: quote(number),
                        kind: Kind::Text,
                    }
                };
                match font {
                    Some(font) => Piece::atom(in_font(font, &piece.math)),
                    None => piece,
                }
            }
            Content::Function(name) => {
                if LIMIT_OPERATORS.contains(&name) || OPERATORS.contains(&name) {
                    Piece::atom(name)
                } else {
                    Piece::atom(format!("op({})", quote(name)))
                }
            }
            // `\colon`; a plain colon is a relation.
            Content::Ordinary { content: ':', .. } => Piece::atom(r#"class("punctuation", \:)"#),
            // As in `|x|`. Typst would put space around these.
            Content::Ordinary {
                content: content @ ('|' | '∥' | '‖'),
                ..
            } => Piece::atom(format!(r#"class("normal", {})"#, symbol(content))),
            Content::Ordinary { content, .. } => {
                let symbol = symbol(content);
                match font {
                    Some(font) => Piece::atom(in_font(font, &symbol)),
                    None => Piece::atom(symbol),
                }
            }
            Content::LargeOp { content, small } => {
                let symbol = symbol(content);
                if small {
                    Piece::atom(format!("inline({symbol})"))
                } else {
                    Piece::atom(symbol)
                }
            }
            Content::BinaryOp { content, .. } | Content::Punctuation(content) => {
                Piece::atom(symbol(content))
            }
            Content::Relation { content, .. } => {
                let mut buffer = [0; 8];
                let text = std::str::from_utf8(content.encode_utf8_to_buf(&mut buffer)).ok()?;
                let mut chars = text
                    .chars()
                    .filter(|c| !matches!(c, '\u{fe00}'..='\u{fe0f}'));
                match (chars.next()?, chars.next()) {
                    (first, None) => Piece::atom(symbol(first)),
                    (first, Some('\u{338}')) => Piece::atom(negated(first)),
                    (first, Some(second)) => Piece::atom(format!(
                        r#"class("relation", {} {})"#,
                        symbol(first),
                        symbol(second)
                    )),
                }
            }
            Content::Delimiter { content, size, ty } => {
                let symbol = format!("\\{content}");
                match (size, ty) {
                    // `\middle`, which the parser reports with this size.
                    (Some(DelimiterSize::Big), DelimiterType::Fence) if self.left_right > 0 => {
                        Piece::atom(format!("mid({symbol})"))
                    }
                    (Some(size), _) => {
                        let em = match size {
                            DelimiterSize::Big => 1.2,
                            DelimiterSize::BIG => 1.8,
                            DelimiterSize::Bigg => 2.4,
                            DelimiterSize::BIGG => 3.0,
                        };
                        Piece::atom(format!("lr({symbol}, size: #{em}em)"))
                    }
                    (None, _) => Piece::atom(symbol),
                }
            }
        })
    }

    fn visual(&mut self, visual: Visual, font: Option<Font>) -> Option<Piece> {
        Some(Piece::atom(match visual {
            Visual::SquareRoot => format!("sqrt({})", self.element(font)?.math),
            Visual::Root => {
                let radicand = self.element(font)?;
                let index = self.element(font)?;
                format!("root({}, {})", index.math, radicand.math)
            }
            Visual::Fraction(line) => {
                let above = self.element(font)?.math;
                let below = self.element(font)?.math;
                if line.is_some_and(|line| line.value == 0.0) {
                    format!("mat(delim: #none, {above}; {below})")
                } else {
                    format!("frac({above}, {below})")
                }
            }
            Visual::Negation => {
                let single = match self.peek() {
                    Some(Event::Content(Content::Relation { content, .. })) => {
                        let mut buffer = [0; 8];
                        let text = std::str::from_utf8(content.encode_utf8_to_buf(&mut buffer));
                        text.ok().and_then(|text| {
                            let mut chars = text.chars();
                            chars.next().filter(|_| chars.next().is_none())
                        })
                    }
                    _ => None,
                };
                match single {
                    Some(relation) => {
                        self.pos += 1;
                        negated(relation)
                    }
                    None => format!("cancel({})", self.element(font)?.math),
                }
            }
        }))
    }

    /// The subscript and superscript that follow the base.
    fn scripts(
        &mut self,
        ty: ScriptType,
        font: Option<Font>,
    ) -> Option<(Option<String>, Option<String>)> {
        let sub = match ty {
            ScriptType::Superscript => None,
            _ => Some(self.element(font)?.math),
        };
        let sup = match ty {
            ScriptType::Subscript => None,
            _ => Some(self.element(font)?.math),
        };
        Some((sub, sup))
    }

    fn script(
        &mut self,
        ty: ScriptType,
        position: ScriptPosition,
        font: Option<Font>,
    ) -> Option<Piece> {
        // `\overset{a}{=}`: the group around a single symbol says nothing.
        let grouped = matches!(
            self.events.get(self.pos..self.pos + 3),
            Some([
                Event::Begin(Grouping::Normal),
                Event::Content(_),
                Event::End
            ])
        );
        self.pos += usize::from(grouped);
        let first = self.peek()?;
        let base = self.element(font)?;
        self.pos += usize::from(grouped);

        // Accents, lines, braces and arrows are scripts of a single character.
        if position == ScriptPosition::AboveBelow
            && let Some(Event::Content(Content::Ordinary { content, .. })) = self.peek()
            && let Some(call) = decoration(*content, ty)
        {
            self.pos += 1;
            return Some(Piece::atom(format!("{call}({})", base.math)));
        }

        let (sub, sup) = self.scripts(ty, font)?;
        let base = match (position, first) {
            // An arrow or equals sign grows with what is written on it.
            (ScriptPosition::AboveBelow, Event::Content(Content::Relation { .. })) => {
                Piece::atom(format!("stretch({})", base.math))
            }
            (ScriptPosition::AboveBelow, _) => Piece::atom(format!("limits({})", base.math)),
            (ScriptPosition::Movable, Event::Content(content)) => match content {
                Content::LargeOp { content, .. } if !is_integral(*content) => base,
                Content::Function(name) if LIMIT_OPERATORS.contains(name) => base,
                _ => Piece::atom(format!("limits({}, inline: #false)", base.math)),
            },
            (ScriptPosition::Movable, _) => {
                Piece::atom(format!("limits({}, inline: #false)", base.math))
            }
            (ScriptPosition::Right, Event::Content(content)) => match content {
                Content::LargeOp { content, .. } if !is_integral(*content) => {
                    Piece::atom(format!("scripts({})", base.math))
                }
                Content::Relation { .. } => Piece::atom(format!("scripts({})", base.math)),
                Content::Function(name) if LIMIT_OPERATORS.contains(name) => {
                    Piece::atom(format!("scripts({})", base.math))
                }
                _ => base,
            },
            (ScriptPosition::Right, _) => base,
        };
        if base.kind != Kind::Other || base.is_empty() {
            let scripts = attachments(sub.as_deref(), sup.as_deref());
            return Some(Piece::other(format!("{}{scripts}", base.math)));
        }
        let mut out = format!("attach({}", base.math);
        if let Some(sub) = sub {
            write!(out, ", b: {sub}").ok()?;
        }
        if let Some(sup) = sup {
            write!(out, ", t: {sup}").ok()?;
        }
        out.push(')');
        Some(Piece::other(out))
    }

    /// The inside of a group whose `Begin` was just read, and its `End`.
    fn group(&mut self, grouping: &Grouping, font: Option<Font>) -> Option<Piece> {
        match grouping {
            Grouping::Normal => {
                // `{,}` and `{=}` are written to lose the space around them.
                let symbol = match self.events.get(self.pos..self.pos + 2) {
                    Some([Event::Content(content), Event::End]) => matches!(
                        content,
                        Content::Punctuation(_)
                            | Content::Relation { .. }
                            | Content::BinaryOp { .. }
                    ),
                    _ => false,
                };
                let inside = self.sequence(font)?;
                self.end()?;
                Some(if symbol {
                    Piece::atom(format!(r#"class("normal", {inside})"#))
                } else {
                    Piece::other(inside)
                })
            }
            Grouping::LeftRight(left, right) => self.left_right(*left, *right, font),
            _ => self.table(grouping, [None, None]),
        }
    }

    fn end(&mut self) -> Option<()> {
        matches!(self.next()?, Event::End).then_some(())
    }

    fn left_right(
        &mut self,
        left: Option<char>,
        right: Option<char>,
        font: Option<Font>,
    ) -> Option<Piece> {
        let start = self.pos;
        // `pmatrix` and the like: the table draws its own delimiters.
        if let Some(Event::Begin(grouping @ (Grouping::Matrix { .. } | Grouping::Array(_)))) =
            self.peek()
            && [left, right]
                .iter()
                .flatten()
                .all(|c| "()[]{}|‖∥".contains(*c))
        {
            self.pos += 1;
            let table = self.table(grouping, [left, right])?;
            if matches!(self.peek(), Some(Event::End)) {
                self.pos += 1;
                return Some(table);
            }
            self.pos = start;
        }
        // `\binom`
        if (left, right) == (Some('('), Some(')'))
            && let Some(Event::Visual(Visual::Fraction(Some(line)))) = self.peek()
            && line.value == 0.0
        {
            self.pos += 1;
            let above = self.element(font)?;
            let below = self.element(font)?;
            if matches!(self.peek(), Some(Event::End)) {
                self.pos += 1;
                return Some(Piece::atom(format!(
                    "binom({}, {})",
                    above.math, below.math
                )));
            }
            self.pos = start;
        }
        self.left_right += 1;
        let inside = self.sequence(font)?;
        self.left_right -= 1;
        self.end()?;
        let delimiter = |c: Option<char>| c.map_or(String::new(), |c| format!("\\{c}"));
        Some(Piece::atom(format!(
            "lr({} {inside} {})",
            delimiter(left),
            delimiter(right)
        )))
    }

    /// An environment of rows and columns, up to and including its `End`.
    fn table(&mut self, grouping: &Grouping, delimiters: [Option<char>; 2]) -> Option<Piece> {
        use ColumnAlignment::{Center, Left, Right};
        let mut delimiters = delimiters;
        let mut columns = Vec::new();
        let mut verticals: Vec<usize> = Vec::new();
        // Pairs of columns that meet at the `&`, as in `aligned`.
        let mut pairs = false;
        let mut display = true;
        let mut repeat = Center;
        match grouping {
            Grouping::Array(spec) => {
                display = false;
                for column in spec {
                    match column {
                        ArrayColumn::Column(alignment) => columns.push(*alignment),
                        ArrayColumn::Separator(_) => verticals.push(columns.len()),
                    }
                }
            }
            Grouping::Matrix { alignment } => {
                display = false;
                repeat = *alignment;
            }
            Grouping::SubArray { alignment } => {
                display = false;
                repeat = *alignment;
            }
            Grouping::Cases { left } => {
                display = false;
                repeat = Left;
                delimiters = if *left {
                    [Some('{'), None]
                } else {
                    [None, Some('}')]
                };
            }
            Grouping::Align { .. }
            | Grouping::Aligned
            | Grouping::Alignat { .. }
            | Grouping::Alignedat { .. }
            | Grouping::Split => pairs = true,
            Grouping::Equation { .. }
            | Grouping::Gather { .. }
            | Grouping::Gathered
            | Grouping::Multline => {}
            Grouping::Normal | Grouping::LeftRight(..) => return None,
        }
        let alignment = |column: usize| match columns.get(column) {
            Some(alignment) => *alignment,
            None if pairs && column.is_multiple_of(2) => Right,
            None if pairs => Left,
            None => repeat,
        };

        self.depth += 1;
        if self.depth > MAX_DEPTH {
            return None;
        }
        let mut rows: Vec<Vec<String>> = vec![Vec::new()];
        let mut horizontals: Vec<usize> = Vec::new();
        loop {
            let mut cell = self.sequence(None)?;
            let row = rows.last_mut()?;
            let column = row.len();
            if display && cell != EMPTY {
                cell = format!("display({cell})");
            }
            if pairs && column % 2 == 1 {
                // Gives a relation at the start its usual space.
                cell = format!("{EMPTY} {cell}");
            } else if pairs && column > 0 {
                cell = format!("wide {cell}");
            }
            row.push(match alignment(column) {
                Left => format!("& {cell}"),
                Right => format!("{cell} &"),
                Center => cell,
            });
            match self.next()? {
                Event::End => break,
                Event::EnvironmentFlow(EnvironmentFlow::Alignment) => {}
                Event::EnvironmentFlow(EnvironmentFlow::NewLine {
                    horizontal_lines, ..
                }) => {
                    if !horizontal_lines.is_empty() {
                        horizontals.push(rows.len());
                    }
                    rows.push(Vec::new());
                }
                Event::EnvironmentFlow(EnvironmentFlow::StartLines { lines }) => {
                    // Comes before the first cell: undo the empty one.
                    rows.last_mut()?.pop();
                    if !lines.is_empty() {
                        horizontals.push(0);
                    }
                }
                _ => return None,
            }
        }
        self.depth -= 1;

        // A line break after the last row does not start another.
        let blank = |row: &Vec<String>| row.len() == 1 && row[0].trim_matches([' ', '&']) == EMPTY;
        if rows.len() > 1 && rows.last().is_some_and(blank) {
            rows.pop();
        }
        let width = rows.iter().map(Vec::len).max()?;
        verticals.retain(|line| *line <= width);
        verticals.dedup();
        horizontals.retain(|line| *line <= rows.len());
        horizontals.dedup();

        let delimiter = |c: Option<char>| match c {
            Some('∥') => "\"‖\"".to_string(),
            Some(c) => format!("\"{c}\""),
            None => "none".to_string(),
        };
        let [left, right] = delimiters;
        let mut out = if delimiters == [None, None] {
            "mat(delim: #none".to_string()
        } else {
            format!("mat(delim: #({}, {})", delimiter(left), delimiter(right))
        };
        match grouping {
            _ if pairs => out.push_str(", row-gap: #0.6em, column-gap: #0em"),
            _ if display => out.push_str(", row-gap: #0.6em"),
            Grouping::SubArray { .. } => {}
            _ => out.push_str(", column-gap: #1em"),
        }
        if !verticals.is_empty() || !horizontals.is_empty() {
            let list = |lines: &[usize]| lines.iter().map(|n| format!("{n}, ")).collect::<String>();
            write!(
                out,
                ", augment: #(vline: ({}), hline: ({}))",
                list(&verticals),
                list(&horizontals)
            )
            .ok()?;
        }
        for (i, row) in rows.iter().enumerate() {
            out.push_str(if i == 0 { ", " } else { "; " });
            out.push_str(&row.join(", "));
        }
        out.push(')');
        Some(Piece::atom(out))
    }
}

fn join(pieces: &[Piece]) -> String {
    let mut out = String::new();
    let mut previous = None;
    for piece in pieces {
        if let Some(previous) = previous {
            if previous != Kind::Text && piece.kind != Kind::Text {
                out.push(' ');
            } else if !out.ends_with('"') && !piece.math.starts_with('"') {
                // Keeps `x` and `bold("a")` apart without a visible space.
                out.push_str("/**/");
            }
        }
        out.push_str(&piece.math);
        previous = Some(piece.kind);
    }
    if out.is_empty() {
        out.push_str(EMPTY);
    }
    out
}

fn attachments(sub: Option<&str>, sup: Option<&str>) -> String {
    let mut out = String::new();
    for (sign, script) in [('_', sub), ('^', sup)] {
        let Some(script) = script else { continue };
        out.push(sign);
        let plain = script.chars().all(|c| c.is_ascii_digit())
            || (script.len() == 1 && script.chars().all(|c| c.is_ascii_alphabetic()));
        if plain {
            out.push_str(script);
        } else {
            write!(out, "({script})").unwrap();
        }
    }
    out
}

/// A Typst string. Typst drops spaces at the ends of text in a formula, so
/// those become no-break spaces.
fn quote(text: &str) -> String {
    let trimmed = text.trim();
    let space = |ends: bool| if ends { "\u{a0}" } else { "" };
    let inside = trimmed.split_whitespace().collect::<Vec<_>>().join(" ");
    format!(
        "\"{}{}{}\"",
        space(text.starts_with(char::is_whitespace)),
        escape_typst_string(&inside),
        space(!trimmed.is_empty() && text.ends_with(char::is_whitespace))
    )
}

/// A character as a symbol, never as syntax.
fn symbol(c: char) -> String {
    match c {
        '-' => "−".to_string(),
        '*' => "∗".to_string(),
        '+' | '=' | '<' | '>' | '!' => c.to_string(),
        c if c.is_ascii_alphanumeric() => c.to_string(),
        c if c.is_ascii_punctuation() => format!("\\{c}"),
        c if c.is_alphanumeric()
            || matches!(c, '\u{a1}'..='\u{ac}' | '\u{ae}'..='\u{ff}' | '\u{2190}'..='\u{2bff}') =>
        {
            c.to_string()
        }
        c => format!("\\u{{{:x}}}", u32::from(c)),
    }
}

fn in_font(font: Font, math: &str) -> String {
    match font {
        Font::UpRight => format!("upright({math})"),
        Font::Italic => format!("italic({math})"),
        Font::Bold => format!("upright(bold({math}))"),
        Font::BoldItalic | Font::BoldSymbol => format!("bold({math})"),
        Font::Script => format!("cal({math})"),
        Font::BoldScript => format!("bold(cal({math}))"),
        Font::Fraktur => format!("frak({math})"),
        Font::BoldFraktur => format!("bold(frak({math}))"),
        Font::Monospace => format!("mono({math})"),
        Font::SansSerif => format!("upright(sans({math}))"),
        Font::BoldSansSerif => format!("upright(bold(sans({math})))"),
        Font::SansSerifItalic => format!("italic(sans({math}))"),
        Font::SansSerifBoldItalic => format!("italic(bold(sans({math})))"),
        Font::DoubleStruck | Font::DoubleStruckItalic => format!("bb({math})"),
    }
}

/// The Typst function for what LaTeX accents and braces put on their base.
fn decoration(c: char, ty: ScriptType) -> Option<&'static str> {
    Some(match (ty, c) {
        (ScriptType::Superscript, c) => match c {
            '´' => "acute",
            '‾' => "overline",
            '˘' => "breve",
            'ˇ' => "caron",
            '˙' => "dot",
            '¨' => "dot.double",
            '`' => "grave",
            '^' => "hat",
            '~' => "tilde",
            '˚' => "circle",
            '→' => "arrow",
            '←' => "arrow.l",
            '↔' => "arrow.l.r",
            '⇀' => "harpoon",
            '↼' => "harpoon.lt",
            '⏜' => "overparen",
            '⏠' => "overshell",
            '⏞' => "overbrace",
            '⎴' => "overbracket",
            _ => return None,
        },
        (ScriptType::Subscript, c) => match c {
            '_' => "underline",
            '⏝' => "underparen",
            '⏡' => "undershell",
            '⏟' => "underbrace",
            '⎵' => "underbracket",
            _ => return None,
        },
        (ScriptType::SubSuperscript, _) => return None,
    })
}

fn is_integral(c: char) -> bool {
    matches!(c, '∫'..='∳' | '⨋'..='⨜')
}

/// The negated form of a relation, or the relation struck through.
fn negated(c: char) -> String {
    let negated = match c {
        '=' => '≠',
        '<' => '≮',
        '>' => '≯',
        '≤' => '≰',
        '≥' => '≱',
        '≡' => '≢',
        '∼' => '≁',
        '≃' => '≄',
        '≅' => '≇',
        '≈' => '≉',
        '∈' => '∉',
        '∋' => '∌',
        '∣' => '∤',
        '∥' => '∦',
        '⊂' => '⊄',
        '⊃' => '⊅',
        '⊆' => '⊈',
        '⊇' => '⊉',
        '≺' => '⊀',
        '≻' => '⊁',
        '⊢' => '⊬',
        '⊨' => '⊭',
        '←' => '↚',
        '→' => '↛',
        '↔' => '↮',
        '⇐' => '⇍',
        '⇒' => '⇏',
        '⇔' => '⇎',
        c => return format!("cancel({})", symbol(c)),
    };
    negated.to_string()
}

fn space(width: Dimension) -> Option<String> {
    let points = match width.unit {
        DimensionUnit::Em | DimensionUnit::Mu => 10.0,
        DimensionUnit::Ex => 4.5,
        DimensionUnit::Pt | DimensionUnit::Bp => 1.0,
        DimensionUnit::Pc | DimensionUnit::Cc => 12.0,
        DimensionUnit::Dd => 1.07,
        DimensionUnit::In => 72.0,
        DimensionUnit::Cm => 28.35,
        DimensionUnit::Mm => 2.835,
        DimensionUnit::Sp => 1.0 / 65536.0,
    };
    let em = width.value * points / 10.0;
    if !(-MAX_NEGATIVE_EM..=MAX_EM).contains(&em) {
        return None;
    }
    let close = |to: f32| (em - to).abs() < 0.001;
    Some(if close(1.0 / 6.0) {
        "thin".to_string()
    } else if close(2.0 / 9.0) {
        "med".to_string()
    } else if close(5.0 / 18.0) {
        "thick".to_string()
    } else if close(1.0) {
        "quad".to_string()
    } else if close(2.0) {
        "wide".to_string()
    } else {
        format!("#h({em:.3}em)")
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn typst(src: &str) -> String {
        from_latex(src).unwrap_or_else(|| panic!("not translated: {src}"))
    }

    #[test]
    fn everyday_math() {
        for (latex, expected) in [
            ("E = mc^2", "E = m c^2"),
            (r"\sum_{k=1}^n a_k b_k", "∑_(k = 1)^n a_k b_k"),
            (r"\sqrt{3x-1}", "sqrt(3 x − 1)"),
            (r"\sqrt[3]{x}", "root(3, x)"),
            (r"\frac{a,b}{2}", r"frac(a \, b, 2)"),
            (r"\binom nk", "binom(n, k)"),
            (r"f'_1(x)^2", r"f'_1 \( x \)^2"),
            (r"\sin^2 x + \operatorname{foo}", r#"sin^2 x + op("foo")"#),
            (r"\lim_{x \to 0}", "lim_(x → 0)"),
            (r"\mathrm{max}\,\mathbb{R}", "upright(m a x) thin bb(R)"),
            (r"\hat x \overline{AB}", "hat(x) overline(A B)"),
            (r"\underbrace{a}_{n}", "limits(underbrace(a))_n"),
            (r"\xrightarrow{f}", "stretch(→)^f"),
            (r"a \ne b \not\in c", "a ≠ b ∉ c"),
            (r"\left( x \middle| y \right]", r"lr(\( x mid(\|) y \])"),
            (r"\text{if } x\text{ is \%}", "\"if\u{a0}\"x\"\u{a0}is %\""),
            (r"\Leftarrow \cap", "⇐ ∩"),
            (r"\color{red} x", "text(fill: #rgb(255, 0, 0), x)"),
        ] {
            assert_eq!(typst(latex), expected, "{latex}");
        }
    }

    #[test]
    fn environments() {
        for (latex, expected) in [
            (
                r"\begin{pmatrix} 1 & 2 \\ 3 & 4 \\ \end{pmatrix}",
                r#"mat(delim: #("(", ")"), column-gap: #1em, 1, 2; 3, 4)"#,
            ),
            (
                r"\begin{vmatrix} a \end{vmatrix}",
                r#"mat(delim: #("|", "|"), column-gap: #1em, a)"#,
            ),
            (
                r"\begin{cases} 1 & x \\ 0 \end{cases}",
                r#"mat(delim: #("{", none), column-gap: #1em, & 1, & x; & 0)"#,
            ),
            (
                r"\begin{aligned} a &= b \\ &= c \end{aligned}",
                concat!(
                    r#"mat(delim: #none, row-gap: #0.6em, column-gap: #0em, "#,
                    r#"display(a) &, & "" display(= b); "" &, & "" display(= c))"#
                ),
            ),
            (
                r"\begin{array}{r|c} \hline 1 & 2 \\ \hline \end{array}",
                concat!(
                    r#"mat(delim: #none, column-gap: #1em, "#,
                    r#"augment: #(vline: (1, ), hline: (0, 1, )), 1 &, 2)"#
                ),
            ),
        ] {
            assert_eq!(typst(latex), expected, "{latex}");
        }
    }

    #[test]
    fn older_tex_is_rewritten() {
        assert_eq!(typst(r"{a \over b}"), "frac(a, b)");
        assert_eq!(
            typst(r"{ {a \over \{} \over \overline{b} }"),
            r"frac(frac(a, \{), overline(b))"
        );
        assert_eq!(typst(r"a \over b"), "frac(a, b)");
        assert_eq!(typst(r"\mbox{a b}"), "\"a b\"");
        assert!(typst(r"a \\ b").starts_with("mat(delim: #none"));
    }

    #[test]
    fn typst_syntax_in_a_formula_stays_text() {
        assert_eq!(typst("a/b_c"), r"a \/ b_c");
        assert_eq!(typst(r##"\text{"#panic()\\}"##), r##""\"#panic()\\\\""##);
        assert_eq!(
            typst("ab(c: d, ..e; f)"),
            r"a b \( c \: d \, \. \. e \; f \)"
        );
        for refused in [
            r"\",
            "}",
            "a & b",
            "x $ #panic(1)",
            r"\nope",
            "%",
            r"\hspace{99em}",
        ] {
            assert_eq!(from_latex(refused), None, "{refused}");
        }
    }

    /// A random formula of nested commands, all of which LaTeX accepts.
    #[cfg(feature = "pdf")]
    fn formula(next: &mut impl FnMut(usize) -> usize, depth: usize) -> String {
        const LEAVES: &[&str] = &[
            "x",
            "A",
            "12",
            "3.14",
            "1,000",
            "+",
            "-",
            "=",
            "<",
            "*",
            "/",
            ",",
            ";",
            ":",
            ".",
            "!",
            "?",
            "|",
            "'",
            "(",
            ")",
            "[",
            "]",
            "@",
            "\"",
            "`",
            "é",
            "∑",
            "“",
            "漢",
            "\u{301}",
            r"\alpha",
            r"\Gamma",
            r"\sum",
            r"\int",
            r"\lim",
            r"\sin",
            r"\to",
            r"\|",
            r"\{",
            r"\}",
            r"\,",
            r"\!",
            r"\quad",
            r"\ ",
            "~",
            r"\text{ a \# $ `b` // /* }",
            r"\text{}",
            "{}",
            r"\neq",
            r"\not=",
            r"\not\alpha",
            r"\colon",
            r"\ldots",
            r"\_",
            r"\$",
            r"\#",
            r"\&",
            r"\operatorname{a b}",
            r"\infty",
            r"\coloneqq",
            r"\prime",
            r"\displaystyle",
            r"\bf",
            r"\color{red}",
            r"\hspace{1em}",
            r"\mkern-3mu",
            r"\big(",
            r"\Bigg|",
            r"\smallint",
        ];
        const ONE: &[&str] = &[
            "sqrt",
            "hat",
            "bar",
            "vec",
            "overline",
            "underline",
            "overbrace",
            "underbrace",
            "mathbf",
            "mathrm",
            "mathbb",
            "mathcal",
            "mathfrak",
            "boldsymbol",
            "mathtt",
            "widetilde",
            "xrightarrow",
            "pmod",
            "not",
            "dot",
            "overrightarrow",
            "ddot",
            "check",
        ];
        const TWO: &[&str] = &["frac", "binom", "overset", "underset", "dfrac", "stackrel"];
        const TABLES: &[&str] = &[
            "matrix",
            "pmatrix",
            "bmatrix",
            "Bmatrix",
            "vmatrix",
            "Vmatrix",
            "smallmatrix",
            "cases",
            "rcases",
            "dcases",
            "aligned",
            "align",
            "align*",
            "gathered",
            "gather",
            "split",
            "equation",
            "multline",
            "array}{c|c",
            "array}{|l|r||",
            "subarray}{l",
        ];
        let mut out = String::new();
        for _ in 0..1 + next(4) {
            if depth == 0 {
                out.push_str(LEAVES[next(LEAVES.len())]);
                out.push(' ');
                continue;
            }
            let mut inner = || formula(next, depth - 1);
            let (a, b, c) = (inner(), inner(), inner());
            match next(9) {
                0 => write!(out, "\\{}{{{a}}}", ONE[next(ONE.len())]),
                1 => write!(out, "\\{}{{{a}}}{{{b}}}", TWO[next(TWO.len())]),
                2 => write!(out, "x_{{{a}}}^{{{b}}}"),
                3 => write!(out, "{{{a}}}^{{{b}}}"),
                4 => write!(out, "\\left({a}\\middle|{b}\\right."),
                5 => write!(out, "\\sum_{{{a}}}\\max\\limits_{{{b}}}"),
                6 | 7 => {
                    let name = TABLES[next(TABLES.len())];
                    let end = name.split('}').next().unwrap();
                    let line =
                        ["", r"\hline "][usize::from(name.starts_with("array") && next(2) == 0)];
                    write!(out, "\\begin{{{name}}}{a}&{b}\\\\{line}{c}\\end{{{end}}}")
                }
                _ => write!(out, "\\sqrt[{}]{{{a}}}", next(9)),
            }
            .unwrap();
        }
        out
    }

    /// The deepest formulas the reader accepts are translated and compile.
    #[cfg(feature = "pdf")]
    #[test]
    fn deep_nesting_compiles() {
        const UNITS: &[(&str, &str)] = &[
            (r"\sqrt{", "}"),
            (r"\frac{1}{", "}"),
            (r"\overbrace{", "}"),
            (r"\mathbf{", "}"),
            ("x_{", "}"),
            (r"\left(", r"\right)"),
            (r"\begin{pmatrix}1&", r"\end{pmatrix}"),
            (r"\begin{cases}1&", r"\end{cases}"),
            (r"\begin{aligned}a&=", r"\end{aligned}"),
        ];
        let mut formulas = Vec::new();
        for (i, a) in UNITS.iter().enumerate() {
            for b in &UNITS[..=i] {
                let units = [a, b];
                let mut src = String::from("x");
                for level in 0..31 {
                    let (open, close) = units[level % 2];
                    src = format!("{open}{src}{close}");
                }
                formulas.push(format!("$ {} $", typst(&src)));
            }
        }
        crate::RenderEngine::builder()
            .build_with_templates(Default::default())
            .unwrap()
            .compile_pdf(&formulas.join("\n\n"))
            .unwrap();
    }

    /// Whatever is translated must compile, or one formula costs the whole
    /// PDF. `MARKPLUS_MATH_CASES` overrides the number of formulas.
    #[cfg(feature = "pdf")]
    #[test]
    fn random_formulas_compile() {
        let engine = crate::RenderEngine::builder()
            .build_with_templates(Default::default())
            .unwrap();
        let compile = |formulas: &[String]| {
            engine
                .compile_pdf(&formulas.join("\n\n"))
                .map_err(|e| e.to_string())
        };
        let total = std::env::var("MARKPLUS_MATH_CASES")
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(300);
        let mut seed = 0x9e37_79b9_7f4a_7c15u64;
        let mut next = move |n: usize| {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            (seed % n as u64) as usize
        };
        let mut translated = 0;
        let mut left = total;
        while left > 0 {
            let batch = left.min(100);
            left -= batch;
            let mut formulas = Vec::new();
            for i in 0..batch {
                let depth = next(4);
                let src = formula(&mut next, depth);
                if let Some(math) = from_latex(&src) {
                    let space = if i % 2 == 0 { " " } else { "" };
                    formulas.push(format!("${space}{math}{space}$"));
                }
            }
            translated += formulas.len();
            if compile(&formulas).is_err() {
                for formula in formulas {
                    if let Err(e) = compile(std::slice::from_ref(&formula)) {
                        panic!("{e}\n{formula}");
                    }
                }
            }
        }
        assert!(translated * 3 > total, "only {translated} of {total}");
    }
}
