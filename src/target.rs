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

//! Output targets and the page resources themes and plugins contribute.
//!
//! Themes and plugins share one model: each provides one set per [`Target`].
//! A theme supplies the page (template) and the styling of the basic
//! elements; plugins add renderers for their own nodes on top, plus the
//! [`Assets`] those renderers need. PDF is the Typst target compiled.

use serde::{Deserialize, Serialize};

/// An output format a theme or plugin can provide a set for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Target {
    /// HTML pages.
    Html,
    /// Typst source, and PDF compiled from it.
    Typst,
}

impl Target {
    /// Both targets, in a fixed order.
    pub const ALL: [Target; 2] = [Target::Html, Target::Typst];

    /// Lower-case name (`"html"`, `"typst"`), as used in template context and file names.
    pub fn as_str(self) -> &'static str {
        match self {
            Target::Html => "html",
            Target::Typst => "typst",
        }
    }
}

/// Page-level resources contributed by a theme or plugins, deduplicated and
/// kept in first-seen order. The page template receives them as `assets`.
///
/// - HTML uses `css` (stylesheet text) and `js` (script text).
/// - Typst uses `preamble` (definitions, `#import`s and `#set`/`#show` rules
///   placed before the body).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Assets {
    #[serde(default)]
    pub css: Vec<String>,
    #[serde(default)]
    pub js: Vec<String>,
    #[serde(default)]
    pub preamble: Vec<String>,
}

impl Assets {
    pub fn is_empty(&self) -> bool {
        self.css.is_empty() && self.js.is_empty() && self.preamble.is_empty()
    }

    pub fn push_css(&mut self, css: impl Into<String>) {
        push_unique(&mut self.css, css.into());
    }

    pub fn push_js(&mut self, js: impl Into<String>) {
        push_unique(&mut self.js, js.into());
    }

    pub fn push_preamble(&mut self, preamble: impl Into<String>) {
        push_unique(&mut self.preamble, preamble.into());
    }

    /// Append `other`'s entries after this set's, skipping duplicates.
    pub fn extend(&mut self, other: &Assets) {
        for c in &other.css {
            self.push_css(c.clone());
        }
        for j in &other.js {
            self.push_js(j.clone());
        }
        for p in &other.preamble {
            self.push_preamble(p.clone());
        }
    }
}

fn push_unique(list: &mut Vec<String>, item: String) {
    if !item.is_empty() && !list.contains(&item) {
        list.push(item);
    }
}

/// A rendered body plus the assets its nodes asked for.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RenderedBody {
    pub body: String,
    pub assets: Assets,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn assets_deduplicate_in_first_seen_order() {
        let mut a = Assets::default();
        a.push_css("x");
        a.push_css("y");
        a.push_css("x");
        a.push_js("");
        let mut b = Assets::default();
        b.push_css("y");
        b.push_css("z");
        b.push_preamble("#let p = 1");
        a.extend(&b);
        assert_eq!(a.css, ["x", "y", "z"]);
        assert!(a.js.is_empty());
        assert_eq!(a.preamble, ["#let p = 1"]);
        assert!(!a.is_empty());
        assert!(Assets::default().is_empty());
    }

    #[test]
    fn target_names() {
        assert_eq!(Target::ALL.map(Target::as_str), ["html", "typst"]);
        assert_eq!(serde_json::to_string(&Target::Typst).unwrap(), "\"typst\"");
    }
}
