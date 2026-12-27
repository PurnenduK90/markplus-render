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

use crate::blocks::{RenderBlock, mathml};
use crate::filters::{escape_html, escape_typst_string};
use crate::plugin::RenderState;

pub struct MathBlockRenderer;

impl RenderBlock for MathBlockRenderer {
    fn render_html(node: &Value, st: &mut RenderState, out: &mut String) {
        let src = node.get("src").and_then(Value::as_str).unwrap_or("");
        writeln!(
            out,
            "<p class=\"math-block\" data-math=\"{}\">{}</p>",
            escape_html(src),
            render_html_math(src, true, st)
        )
        .unwrap();
    }

    fn render_typst(node: &Value, _st: &mut RenderState, out: &mut String) {
        let src = node.get("src").and_then(Value::as_str).unwrap_or("");
        out.push_str(&render_typst_math(src, true));
        out.push_str("\n\n");
    }
}

/// Math as MathML, or as its source between `$` / `$$` if it cannot be
/// converted. Adds the MathML styles to the page's assets when used.
pub(crate) fn render_html_math(src: &str, display: bool, st: &mut RenderState) -> String {
    if let Some(mathml) = mathml::from_latex(src, display) {
        st.add_css(mathml::CSS);
        return mathml;
    }
    let delimiter = if display { "$$" } else { "$" };
    let text = html_escape::encode_text(src);
    format!("{delimiter}{text}{delimiter}")
}

/// Render a LaTeX math expression cleanly and safely for Typst.
///
/// Converts supported LaTeX math into Typst math syntax (`$ ... $` for display blocks,
/// `$...$` for inline math). If the expression contains malformed/unbalanced delimiters,
/// unescaped Typst code delimiters, or unsupported LaTeX macros, falls back safely to
/// `#raw(...)` so arbitrary input can never inject Typst code or abort PDF compilation.
pub(crate) fn render_typst_math(src: &str, display: bool) -> String {
    if src.trim().is_empty() {
        return if display {
            "$  $".to_string()
        } else {
            "$ $".to_string()
        };
    }

    if let Some(converted) = try_latex_to_typst(src) {
        let trimmed = converted.trim();
        if trimmed.is_empty() {
            return if display {
                "$  $".to_string()
            } else {
                "$ $".to_string()
            };
        }
        let trailing_bs = trimmed.chars().rev().take_while(|&c| c == '\\').count();
        if trailing_bs % 2 == 0
            && !has_unescaped_dollar_outside_strings(&converted)
            && !has_top_level_hash(&converted)
        {
            return if display {
                format!("$ {trimmed} $")
            } else {
                format!("${trimmed}$")
            };
        }
    }

    let escaped = escape_typst_string(src);
    if display {
        format!("#block(inset: 4pt)[#raw(block: true, \"{escaped}\")]")
    } else {
        format!("#raw(\"{escaped}\")")
    }
}

// ---------------------------------------------------------------------------
// LaTeX -> Typst Math Translator (pure Rust, recursion-capped)
// ---------------------------------------------------------------------------

const MAX_MATH_DEPTH: usize = 32;

#[derive(Clone, Debug)]
enum Tok {
    Space,
    Newline,
    Group(Vec<Tok>),
    Over,
    Sup,
    Sub,
    ParenOpen,
    ParenClose,
    BracketOpen,
    BracketClose,
    Raw(String),
    ScriptAtom(String),
}

fn try_latex_to_typst(src: &str) -> Option<String> {
    if src.contains('`') {
        return None;
    }
    let mut parser = LatexParser {
        src,
        pos: 0,
        depth: 0,
    };
    let toks = parser.parse_seq(false)?;
    if parser.pos != src.len() {
        return None;
    }
    emit_tokens(&toks, true)
}

struct LatexParser<'a> {
    src: &'a str,
    pos: usize,
    depth: usize,
}

impl<'a> LatexParser<'a> {
    fn peek(&self) -> Option<char> {
        self.src[self.pos..].chars().next()
    }

    fn bump(&mut self) -> Option<char> {
        let ch = self.peek()?;
        self.pos += ch.len_utf8();
        Some(ch)
    }

    fn skip_ws(&mut self) {
        while let Some(ch) = self.peek() {
            if matches!(ch, ' ' | '\t' | '\r' | '\n') {
                self.pos += ch.len_utf8();
            } else {
                break;
            }
        }
    }

    fn parse_seq(&mut self, stop_at_brace: bool) -> Option<Vec<Tok>> {
        if self.depth >= MAX_MATH_DEPTH {
            return None;
        }
        self.depth += 1;
        let res = self.parse_seq_inner(stop_at_brace);
        self.depth -= 1;
        res
    }

    fn parse_seq_inner(&mut self, stop_at_brace: bool) -> Option<Vec<Tok>> {
        let mut out = Vec::new();
        while let Some(ch) = self.peek() {
            if stop_at_brace && ch == '}' {
                self.bump();
                return Some(out);
            }
            match ch {
                '}' => return None,
                '{' => {
                    self.bump();
                    let group = self.parse_seq(true)?;
                    out.push(Tok::Group(group));
                }
                '(' => {
                    self.bump();
                    out.push(Tok::ParenOpen);
                }
                ')' => {
                    self.bump();
                    out.push(Tok::ParenClose);
                }
                '[' => {
                    self.bump();
                    out.push(Tok::BracketOpen);
                }
                ']' => {
                    self.bump();
                    out.push(Tok::BracketClose);
                }
                '^' => {
                    self.bump();
                    out.push(Tok::Sup);
                }
                '_' => {
                    self.bump();
                    out.push(Tok::Sub);
                }
                '$' | '#' | '"' | '~' | '%' => {
                    return None;
                }
                '\n' => {
                    self.bump();
                    out.push(Tok::Newline);
                }
                ' ' | '\t' | '\r' => {
                    while let Some(w) = self.peek() {
                        if matches!(w, ' ' | '\t' | '\r') {
                            self.bump();
                        } else {
                            break;
                        }
                    }
                    out.push(Tok::Space);
                }
                '\\' => {
                    self.bump();
                    let tok = self.parse_command()?;
                    if let Some(t) = tok {
                        out.push(t);
                    }
                }
                '0'..='9' => {
                    let start = self.pos;
                    while let Some(c) = self.peek() {
                        if c.is_ascii_digit() || c == '.' {
                            self.bump();
                        } else {
                            break;
                        }
                    }
                    let slice = &self.src[start..self.pos];
                    if slice.ends_with('.') || slice.starts_with('.') {
                        return None;
                    }
                    out.push(Tok::ScriptAtom(slice.to_string()));
                }
                c if c.is_ascii_alphabetic() => {
                    let start = self.pos;
                    while let Some(n) = self.peek() {
                        if n.is_ascii_alphabetic() {
                            self.bump();
                        } else {
                            break;
                        }
                    }
                    let word = &self.src[start..self.pos];
                    if word.len() == 1 || is_typst_math_ident(word) {
                        out.push(Tok::ScriptAtom(word.to_string()));
                    } else if word.len() <= 3 && word.bytes().all(|b| b.is_ascii_lowercase()) {
                        for (idx, b) in word.bytes().enumerate() {
                            if idx > 0 {
                                out.push(Tok::Space);
                            }
                            out.push(Tok::ScriptAtom((b as char).to_string()));
                        }
                    } else {
                        return None;
                    }
                }
                '+' | '-' | '=' | ',' | ';' | ':' | '!' | '?' | '\'' => {
                    self.bump();
                    out.push(Tok::Raw(ch.to_string()));
                }
                '/' => {
                    self.bump();
                    out.push(Tok::Raw("/".to_string()));
                }
                '*' => {
                    self.bump();
                    out.push(Tok::Raw(" * ".to_string()));
                }
                '|' => {
                    self.bump();
                    out.push(Tok::Raw("|".to_string()));
                }
                '<' | '>' => {
                    self.bump();
                    out.push(Tok::Raw(format!(" {ch} ")));
                }
                '.' => {
                    self.bump();
                    out.push(Tok::Raw(".".to_string()));
                }
                _ => return None,
            }
        }
        if stop_at_brace {
            return None;
        }
        Some(out)
    }

    fn parse_command(&mut self) -> Option<Option<Tok>> {
        let next = self.peek()?;
        if !next.is_ascii_alphabetic() {
            self.bump();
            let mapped = match next {
                '{' => Some(Tok::ScriptAtom("brace.l".to_string())),
                '}' => Some(Tok::ScriptAtom("brace.r".to_string())),
                '$' => Some(Tok::Raw("\\$".to_string())),
                '%' => Some(Tok::Raw("\\%".to_string())),
                '&' => Some(Tok::Raw("\\&".to_string())),
                '#' => Some(Tok::Raw("\\#".to_string())),
                '_' => Some(Tok::Raw("\\_".to_string())),
                '|' => Some(Tok::ScriptAtom("bar.v.double".to_string())),
                ',' | ':' | ';' | ' ' => Some(Tok::ScriptAtom("thin".to_string())),
                '!' => None,
                '\\' => Some(Tok::Raw("\\ ".to_string())),
                _ => return None,
            };
            return Some(mapped);
        }

        let start = self.pos;
        while let Some(c) = self.peek() {
            if c.is_ascii_alphabetic() {
                self.bump();
            } else {
                break;
            }
        }
        let cmd = &self.src[start..self.pos];
        match cmd {
            "over" => Some(Some(Tok::Over)),
            "text" | "textrm" | "textup" | "textit" | "textbf" | "mbox" => {
                let raw_arg = self.read_raw_brace_arg()?;
                let escaped = escape_typst_string(&raw_arg);
                Some(Some(Tok::ScriptAtom(format!("\"{escaped}\""))))
            }
            "mathrm" | "operatorname" => {
                let arg = self.read_math_arg()?;
                Some(Some(Tok::ScriptAtom(format!("upright({arg})"))))
            }
            "mathbf" | "boldsymbol" => {
                let arg = self.read_math_arg()?;
                Some(Some(Tok::ScriptAtom(format!("bold({arg})"))))
            }
            "mathit" => {
                let arg = self.read_math_arg()?;
                Some(Some(Tok::ScriptAtom(format!("italic({arg})"))))
            }
            "mathsf" => {
                let arg = self.read_math_arg()?;
                Some(Some(Tok::ScriptAtom(format!("sans({arg})"))))
            }
            "mathtt" => {
                let arg = self.read_math_arg()?;
                Some(Some(Tok::ScriptAtom(format!("mono({arg})"))))
            }
            "mathbb" => {
                let arg = self.read_math_arg()?;
                Some(Some(Tok::ScriptAtom(format!("bb({arg})"))))
            }
            "mathcal" => {
                let arg = self.read_math_arg()?;
                Some(Some(Tok::ScriptAtom(format!("cal({arg})"))))
            }
            "frac" | "dfrac" | "tfrac" => {
                let num = self.read_math_arg()?;
                let den = self.read_math_arg()?;
                Some(Some(Tok::ScriptAtom(format!("frac({num}, {den})"))))
            }
            "binom" | "dbinom" | "tbinom" => {
                let n = self.read_math_arg()?;
                let k = self.read_math_arg()?;
                Some(Some(Tok::ScriptAtom(format!("binom({n}, {k})"))))
            }
            "sqrt" => {
                self.skip_ws();
                let root_opt = if self.peek() == Some('[') {
                    self.bump();
                    let inner = self.read_until_bracket()?;
                    Some(inner)
                } else {
                    None
                };
                let body = self.read_math_arg()?;
                if let Some(n) = root_opt {
                    Some(Some(Tok::ScriptAtom(format!("root({n}, {body})"))))
                } else {
                    Some(Some(Tok::ScriptAtom(format!("sqrt({body})"))))
                }
            }
            "hat" => {
                let arg = self.read_math_arg()?;
                Some(Some(Tok::ScriptAtom(format!("hat({arg})"))))
            }
            "bar" | "overline" => {
                let arg = self.read_math_arg()?;
                Some(Some(Tok::ScriptAtom(format!("overline({arg})"))))
            }
            "underline" => {
                let arg = self.read_math_arg()?;
                Some(Some(Tok::ScriptAtom(format!("underline({arg})"))))
            }
            "tilde" => {
                let arg = self.read_math_arg()?;
                Some(Some(Tok::ScriptAtom(format!("tilde({arg})"))))
            }
            "vec" => {
                let arg = self.read_math_arg()?;
                Some(Some(Tok::ScriptAtom(format!("arrow({arg})"))))
            }
            "left" | "right" => self.parse_delimiter(),
            _ => {
                let typst_sym = map_latex_symbol(cmd)?;
                Some(Some(Tok::ScriptAtom(typst_sym.to_string())))
            }
        }
    }

    fn parse_delimiter(&mut self) -> Option<Option<Tok>> {
        self.skip_ws();
        let ch = self.bump()?;
        match ch {
            '(' => Some(Some(Tok::ParenOpen)),
            ')' => Some(Some(Tok::ParenClose)),
            '[' => Some(Some(Tok::BracketOpen)),
            ']' => Some(Some(Tok::BracketClose)),
            '|' => Some(Some(Tok::Raw("|".to_string()))),
            '.' => Some(None),
            '\\' => {
                let nxt = self.bump()?;
                match nxt {
                    '{' => Some(Some(Tok::ScriptAtom("brace.l".to_string()))),
                    '}' => Some(Some(Tok::ScriptAtom("brace.r".to_string()))),
                    '|' => Some(Some(Tok::ScriptAtom("bar.v.double".to_string()))),
                    _ => None,
                }
            }
            _ => None,
        }
    }

    fn read_raw_brace_arg(&mut self) -> Option<String> {
        self.skip_ws();
        if self.bump()? != '{' {
            return None;
        }
        let mut depth = 1usize;
        let start = self.pos;
        while let Some(ch) = self.peek() {
            if ch == '\\' {
                self.bump();
                self.bump()?;
                continue;
            }
            if ch == '{' {
                depth += 1;
            } else if ch == '}' {
                depth -= 1;
                if depth == 0 {
                    let content = &self.src[start..self.pos];
                    self.bump();
                    return Some(unescape_latex_text_arg(content));
                }
            }
            self.bump();
        }
        None
    }

    fn read_until_bracket(&mut self) -> Option<String> {
        let start = self.pos;
        while let Some(ch) = self.peek() {
            if ch == ']' {
                let slice = &self.src[start..self.pos];
                self.bump();
                return try_latex_to_typst(slice);
            }
            self.bump();
        }
        None
    }

    fn read_math_arg(&mut self) -> Option<String> {
        self.skip_ws();
        if self.peek() == Some('{') {
            self.bump();
            let toks = self.parse_seq(true)?;
            let rendered = emit_tokens(&toks, false)?;
            if rendered.trim().is_empty() {
                return None;
            }
            Some(rendered.trim().to_string())
        } else if self.peek() == Some('\\') {
            self.bump();
            let tok = self.parse_command()??;
            emit_tokens(&[tok], false)
        } else {
            let ch = self.bump()?;
            if ch.is_ascii_alphanumeric() {
                Some(ch.to_string())
            } else {
                None
            }
        }
    }
}

fn unescape_latex_text_arg(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut chars = s.chars();
    while let Some(c) = chars.next() {
        if c == '\\' {
            if let Some(n) = chars.next() {
                match n {
                    '$' | '%' | '&' | '#' | '_' | '{' | '}' | '\\' => out.push(n),
                    _ => {
                        out.push('\\');
                        out.push(n);
                    }
                }
            }
        } else {
            out.push(c);
        }
    }
    out
}

fn emit_tokens(toks: &[Tok], check_balance: bool) -> Option<String> {
    if let Some(over_idx) = toks.iter().position(|t| matches!(t, Tok::Over)) {
        let lhs = &toks[..over_idx];
        let rhs = &toks[over_idx + 1..];
        if rhs.iter().any(|t| matches!(t, Tok::Over)) {
            return None;
        }
        let l = emit_tokens(lhs, true)?;
        let r = emit_tokens(rhs, true)?;
        let lt = l.trim();
        let rt = r.trim();
        if lt.is_empty() || rt.is_empty() {
            return None;
        }
        return Some(format!("frac({lt}, {rt})"));
    }

    if check_balance {
        let mut paren = 0isize;
        let mut bracket = 0isize;
        for t in toks {
            match t {
                Tok::ParenOpen => paren += 1,
                Tok::ParenClose => {
                    paren -= 1;
                    if paren < 0 {
                        return None;
                    }
                }
                Tok::BracketOpen => bracket += 1,
                Tok::BracketClose => {
                    bracket -= 1;
                    if bracket < 0 {
                        return None;
                    }
                }
                _ => {}
            }
        }
        if paren != 0 || bracket != 0 {
            return None;
        }
    }

    let mut out = String::new();
    let mut i = 0usize;
    let mut had_base = false;
    let mut last_script_op: Option<char> = None;

    while i < toks.len() {
        match &toks[i] {
            Tok::Space => {
                if !out.ends_with(' ') && !out.ends_with('\n') && !out.is_empty() {
                    out.push(' ');
                }
                i += 1;
            }
            Tok::Newline => {
                if !out.ends_with('\n') {
                    out.push('\n');
                }
                i += 1;
            }
            Tok::Over => return None,
            Tok::Sup | Tok::Sub => {
                if !had_base {
                    return None;
                }
                let op = if matches!(toks[i], Tok::Sup) {
                    '^'
                } else {
                    '_'
                };
                if last_script_op == Some(op) {
                    return None;
                }
                i += 1;
                while i < toks.len() && matches!(toks[i], Tok::Space) {
                    i += 1;
                }
                if i >= toks.len() {
                    return None;
                }
                let arg_str = match &toks[i] {
                    Tok::Group(inner) => {
                        let rendered = emit_tokens(inner, true)?;
                        let trimmed = rendered.trim();
                        if trimmed.is_empty() {
                            return None;
                        }
                        if is_simple_script_atom(trimmed) {
                            trimmed.to_string()
                        } else {
                            format!("({trimmed})")
                        }
                    }
                    Tok::ScriptAtom(atom) => atom.clone(),
                    _ => return None,
                };
                out.push(op);
                out.push_str(&arg_str);
                i += 1;
                had_base = true;
                last_script_op = Some(op);
            }
            Tok::Group(inner) => {
                if inner.is_empty() {
                    return None;
                }
                let rendered = emit_tokens(inner, true)?;
                let trimmed = rendered.trim();
                if trimmed.is_empty() {
                    return None;
                }
                if needs_math_space(&out, trimmed) {
                    out.push(' ');
                }
                if inner.iter().any(|t| matches!(t, Tok::Over)) {
                    out.push_str(trimmed);
                } else {
                    out.push('(');
                    out.push_str(trimmed);
                    out.push(')');
                }
                i += 1;
                had_base = true;
                last_script_op = None;
            }
            Tok::ParenOpen => {
                out.push('(');
                i += 1;
                had_base = false;
                last_script_op = None;
            }
            Tok::ParenClose => {
                out.push(')');
                i += 1;
                had_base = true;
                last_script_op = None;
            }
            Tok::BracketOpen => {
                out.push('[');
                i += 1;
                had_base = false;
                last_script_op = None;
            }
            Tok::BracketClose => {
                out.push(']');
                i += 1;
                had_base = true;
                last_script_op = None;
            }
            Tok::ScriptAtom(atom) => {
                if needs_math_space(&out, atom) {
                    out.push(' ');
                }
                out.push_str(atom);
                i += 1;
                had_base = true;
                last_script_op = None;
            }
            Tok::Raw(s) => {
                let st = s.trim();
                if matches!(st, "/" | "*") && !had_base {
                    return None;
                }
                out.push_str(s);
                i += 1;
                had_base = st == "|";
                last_script_op = None;
            }
        }
    }

    if out.trim_end().ends_with('/') || out.trim_end().ends_with('*') {
        return None;
    }

    Some(out)
}

fn is_simple_script_atom(s: &str) -> bool {
    !s.is_empty()
        && s.chars().all(|c| c.is_ascii_alphanumeric())
        && (s.chars().all(|c| c.is_ascii_digit()) || s.len() == 1)
}

fn needs_math_space(out: &str, next: &str) -> bool {
    let Some(last) = out.chars().last() else {
        return false;
    };
    let Some(first) = next.chars().next() else {
        return false;
    };
    (last.is_ascii_alphabetic() && first.is_ascii_alphanumeric())
        || (last.is_ascii_alphanumeric() && first.is_ascii_alphabetic())
}

fn has_unescaped_dollar_outside_strings(s: &str) -> bool {
    let mut in_str = false;
    let mut chars = s.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\\' {
            let _ = chars.next();
            continue;
        }
        if c == '"' {
            in_str = !in_str;
            continue;
        }
        if c == '$' && !in_str {
            return true;
        }
    }
    in_str
}

fn has_top_level_hash(s: &str) -> bool {
    let mut in_str = false;
    let mut chars = s.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\\' {
            let _ = chars.next();
            continue;
        }
        if c == '"' {
            in_str = !in_str;
            continue;
        }
        if c == '#' && !in_str {
            return true;
        }
    }
    false
}

fn is_typst_math_ident(w: &str) -> bool {
    matches!(
        w,
        "sin"
            | "cos"
            | "tan"
            | "cot"
            | "sec"
            | "csc"
            | "arcsin"
            | "arccos"
            | "arctan"
            | "sinh"
            | "cosh"
            | "tanh"
            | "log"
            | "ln"
            | "exp"
            | "lim"
            | "sup"
            | "inf"
            | "max"
            | "min"
            | "det"
            | "dim"
            | "gcd"
            | "ker"
            | "mod"
            | "deg"
            | "arg"
            | "pi"
    )
}

fn map_latex_symbol(cmd: &str) -> Option<&'static str> {
    match cmd {
        "alpha" => Some("alpha"),
        "beta" => Some("beta"),
        "gamma" => Some("gamma"),
        "delta" => Some("delta"),
        "epsilon" => Some("epsilon"),
        "zeta" => Some("zeta"),
        "eta" => Some("eta"),
        "theta" => Some("theta"),
        "iota" => Some("iota"),
        "kappa" => Some("kappa"),
        "lambda" => Some("lambda"),
        "mu" => Some("mu"),
        "nu" => Some("nu"),
        "xi" => Some("xi"),
        "pi" => Some("pi"),
        "rho" => Some("rho"),
        "sigma" => Some("sigma"),
        "tau" => Some("tau"),
        "upsilon" => Some("upsilon"),
        "phi" => Some("phi"),
        "chi" => Some("chi"),
        "psi" => Some("psi"),
        "omega" => Some("omega"),
        "varepsilon" => Some("epsilon.alt"),
        "varphi" => Some("phi.alt"),
        "vartheta" => Some("theta.alt"),
        "varrho" => Some("rho.alt"),
        "varsigma" => Some("sigma.alt"),
        "varpi" => Some("pi.alt"),
        "Gamma" => Some("Gamma"),
        "Delta" => Some("Delta"),
        "Theta" => Some("Theta"),
        "Lambda" => Some("Lambda"),
        "Xi" => Some("Xi"),
        "Pi" => Some("Pi"),
        "Sigma" => Some("Sigma"),
        "Upsilon" => Some("Upsilon"),
        "Phi" => Some("Phi"),
        "Psi" => Some("Psi"),
        "Omega" => Some("Omega"),
        "sum" => Some("sum"),
        "prod" => Some("product"),
        "int" => Some("integral"),
        "iint" => Some("integral.double"),
        "iiint" => Some("integral.triple"),
        "oint" => Some("integral.cont"),
        "lim" => Some("lim"),
        "limsup" => Some("lim sup"),
        "liminf" => Some("lim inf"),
        "sup" => Some("sup"),
        "inf" => Some("inf"),
        "max" => Some("max"),
        "min" => Some("min"),
        "log" => Some("log"),
        "ln" => Some("ln"),
        "exp" => Some("exp"),
        "sin" => Some("sin"),
        "cos" => Some("cos"),
        "tan" => Some("tan"),
        "cot" => Some("cot"),
        "sec" => Some("sec"),
        "csc" => Some("csc"),
        "arcsin" => Some("arcsin"),
        "arccos" => Some("arccos"),
        "arctan" => Some("arctan"),
        "sinh" => Some("sinh"),
        "cosh" => Some("cosh"),
        "tanh" => Some("tanh"),
        "det" => Some("det"),
        "dim" => Some("dim"),
        "gcd" => Some("gcd"),
        "ker" => Some("ker"),
        "mod" | "bmod" => Some("mod"),
        "deg" => Some("deg"),
        "arg" => Some("arg"),
        "leq" | "le" => Some("<="),
        "geq" | "ge" => Some(">="),
        "neq" | "ne" => Some("!="),
        "pm" => Some("plus.minus"),
        "mp" => Some("minus.plus"),
        "times" => Some("times"),
        "div" => Some("div"),
        "cdot" => Some("dot"),
        "cdots" => Some("dots.c"),
        "ldots" | "dots" => Some("dots.h"),
        "vdots" => Some("dots.v"),
        "ddots" => Some("dots.down"),
        "approx" => Some("approx"),
        "equiv" => Some("equiv"),
        "sim" => Some("tilde.op"),
        "simeq" => Some("tilde.eq"),
        "cong" => Some("tilde.equiv"),
        "propto" => Some("prop"),
        "subset" => Some("subset"),
        "subseteq" => Some("subset.eq"),
        "supset" => Some("supset"),
        "supseteq" => Some("supset.eq"),
        "in" => Some("in"),
        "notin" => Some("in.not"),
        "cup" => Some("union"),
        "cap" => Some("sect"),
        "emptyset" | "varnothing" => Some("emptyset"),
        "forall" => Some("forall"),
        "exists" => Some("exists"),
        "neg" | "lnot" => Some("not"),
        "land" | "wedge" => Some("and"),
        "lor" | "vee" => Some("or"),
        "infty" => Some("oo"),
        "partial" => Some("diff"),
        "nabla" => Some("nabla"),
        "to" | "rightarrow" => Some("->"),
        "leftarrow" => Some("<-"),
        "leftrightarrow" => Some("<->"),
        "Rightarrow" => Some("=>"),
        "Leftarrow" => Some("<="),
        "Leftrightarrow" => Some("<=>"),
        "mapsto" => Some("|->"),
        "quad" => Some("quad"),
        "qquad" => Some("wide"),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn latex_converter_handles_standard_math_and_safely_falls_back() {
        assert_eq!(render_typst_math("x^2", false), "$x^2$");
        assert_eq!(render_typst_math("E = mc^2", true), "$ E = m c^2 $");
        assert_eq!(
            render_typst_math("\\sqrt{3x-1}+(1+x)^2", false),
            "$sqrt(3 x-1)+(1+x)^2$"
        );
        assert_eq!(
            render_typst_math("\\sum_{k=1}^n a_k b_k", false),
            "$sum_(k=1)^n a_k b_k$"
        );
        assert_eq!(
            render_typst_math(" x = {-b \\pm \\sqrt{b^2-4ac} \\over 2a} ", true),
            "$ x = frac(-b plus.minus sqrt(b^2-4 a c), 2 a) $"
        );
        assert_eq!(
            render_typst_math("\\text{Hello $x^2$}", true),
            "$ \"Hello $x^2$\" $"
        );
        // Injection attempts and unbalanced syntax hit safe raw fallback
        assert_eq!(
            render_typst_math("x $ #panic(\"pwned\")", false),
            "#raw(\"x $ #panic(\\\"pwned\\\")\")"
        );
        assert_eq!(render_typst_math("^", false), "#raw(\"^\")");
        assert_eq!(
            render_typst_math("Inline `first", false),
            "#raw(\"Inline `first\")"
        );
        assert_eq!(render_typst_math("a<b>c</b>", false), "#raw(\"a<b>c</b>\")");
        assert_eq!(
            render_typst_math("{a*b*c} _c_ d", true),
            "#block(inset: 4pt)[#raw(block: true, \"{a*b*c} _c_ d\")]"
        );
    }
}
