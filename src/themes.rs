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

//! The built-in themes, embedded in the crate (no filesystem needed, so they
//! work in WASM builds):
//!
//! | Theme | Target | Extends | Look |
//! |---|---|---|---|
//! | [`paper`] | HTML | – | clean single-column article, serif body, optional inline contents |
//! | [`docs`] | HTML | `paper` | documentation layout: sticky sidebar TOC with section highlight and collapsible entries |
//! | [`simple`] | Typst/PDF | – | clean single-column PDF, title block, page numbers |
//! | [`report`] | Typst/PDF | `simple` | cover page, contents, running headers/footers, numbered headings, chapter breaks |
//!
//! They are ordinary theme folders under `themes/` in this crate, so the
//! bundles built here equal what [`ThemeBundle::from_dir`] loads from
//! [`themes_dir`]. An engine has only the minimal `default` theme until these
//! are registered:
//!
//! ```no_run
//! use markplus_render::{RenderEngine, themes};
//!
//! let engine = themes::register_default_themes(RenderEngine::builder())
//!     .with_theme_variable("accent", "#0b5")
//!     .build()?;
//! # let asset = markplus_render::SiteAsset::new(None, vec![]);
//! let html = engine.render_html_with_theme(&asset, "docs")?;
//! # Ok::<(), markplus_render::RenderError>(())
//! ```
//!
//! With the `pdf-fonts` feature (on by default), [`default_fallback_fonts`]
//! holds every font the PDF themes name, so PDFs need no host fonts.
//!
//! To add a built-in theme, create `themes/<name>/` and list its files in an
//! `embed!` below; a test compares the list with the folder.

use crate::theme::FileKind;
use crate::{RenderEngineBuilder, Target, ThemeBundle, ThemeManifest, ThemeSet};

/// The HTML themes, in registration order.
pub const HTML_THEMES: [&str; 2] = ["paper", "docs"];
/// The Typst/PDF themes, in registration order.
pub const PDF_THEMES: [&str; 2] = ["simple", "report"];
/// All four, parents before the themes that extend them. The minimal `default`
/// theme is not listed: every engine has it.
pub const THEME_NAMES: [&str; 4] = ["paper", "docs", "simple", "report"];

/// Font families the PDF themes name. All are in [`default_fallback_fonts`].
pub const FONT_FAMILIES: [&str; 4] = [
    "Libertinus Serif",
    "New Computer Modern",
    "New Computer Modern Math",
    "DejaVu Sans Mono",
];

/// A theme embedded in the crate: `theme.toml` and its files, keyed by path
/// relative to the theme directory.
struct Embedded {
    name: &'static str,
    manifest: &'static str,
    files: &'static [(&'static str, &'static str)],
}

macro_rules! embed {
    ($theme:literal, [$($path:literal),* $(,)?]) => {
        Embedded {
            name: $theme,
            manifest: include_str!(concat!("../themes/", $theme, "/theme.toml")),
            files: &[$(($path, include_str!(concat!("../themes/", $theme, "/", $path)))),*],
        }
    };
}

const DEFAULT: Embedded = embed!(
    "default",
    [
        "html/page.html.jinja",
        "html/theme.css",
        "typst/page.typ.jinja",
        "typst/theme.typ",
    ]
);

const PAPER: Embedded = embed!(
    "paper",
    [
        "html/base.html.jinja",
        "html/page.html.jinja",
        "html/partials/footer.html.jinja",
        "html/partials/header.html.jinja",
        "html/theme.css",
    ]
);

const DOCS: Embedded = embed!(
    "docs",
    ["html/page.html.jinja", "html/theme.css", "html/theme.js"]
);

const SIMPLE: Embedded = embed!(
    "simple",
    [
        "typst/page.typ.jinja",
        "typst/partials/setup.typ.jinja",
        "typst/theme.typ",
    ]
);

const REPORT: Embedded = embed!("report", ["typst/page.typ.jinja", "typst/report.typ"]);

const EMBEDDED: [&Embedded; 4] = [&PAPER, &DOCS, &SIMPLE, &REPORT];

impl Embedded {
    fn bundle(&self) -> ThemeBundle {
        let manifest =
            ThemeManifest::from_toml_str(self.manifest).expect("embedded theme.toml is valid");
        let mut bundle = ThemeBundle::new(manifest);
        for target in Target::ALL {
            let prefix = format!("{}/", target.as_str());
            let mut files: Vec<_> = self
                .files
                .iter()
                .filter_map(|(path, src)| Some((path.strip_prefix(&prefix)?, *src)))
                .collect();
            if files.is_empty() {
                continue;
            }
            files.sort();
            let mut set = ThemeSet::new();
            for (path, src) in files {
                let kind = FileKind::of(target, path).expect("embedded file has a use");
                set.add_file(kind, path, src.into())
                    .expect("embedded text is UTF-8");
            }
            bundle = bundle.with_set(target, set);
        }
        bundle
    }
}

/// The minimal `default` theme every engine starts with.
pub(crate) fn builtin_default() -> ThemeBundle {
    DEFAULT.bundle()
}

/// `paper`: clean single-column HTML article.
pub fn paper() -> ThemeBundle {
    PAPER.bundle()
}

/// `docs`: HTML documentation layout with a sidebar TOC. Extends `paper`:
/// register both (see [`theme_chain`] / [`register_default_themes`]).
pub fn docs() -> ThemeBundle {
    DOCS.bundle()
}

/// `simple`: clean single-column Typst/PDF document.
pub fn simple() -> ThemeBundle {
    SIMPLE.bundle()
}

/// `report`: Typst/PDF report with cover, contents, headers and footers.
/// Extends `simple`: register both (see [`theme_chain`] /
/// [`register_default_themes`]).
pub fn report() -> ThemeBundle {
    REPORT.bundle()
}

/// The theme called `name`, if it is one of [`THEME_NAMES`].
pub fn theme(name: &str) -> Option<ThemeBundle> {
    EMBEDDED.iter().find(|t| t.name == name).map(|t| t.bundle())
}

/// `name` and the themes it extends, parent first (e.g. `docs` gives
/// `[paper, docs]`): everything to register for `name` to resolve. Empty if
/// `name` is not one of [`THEME_NAMES`].
pub fn theme_chain(name: &str) -> Vec<ThemeBundle> {
    let mut chain = Vec::new();
    let mut next = Some(name.to_string());
    while let Some(bundle) = next.as_deref().and_then(theme) {
        if chain
            .iter()
            .any(|b: &ThemeBundle| b.name() == bundle.name())
        {
            break;
        }
        next = bundle.manifest.extends.clone();
        chain.push(bundle);
    }
    chain.reverse();
    chain
}

/// All four themes ([`THEME_NAMES`] order: parents first).
pub fn default_themes() -> Vec<ThemeBundle> {
    EMBEDDED.iter().map(|t| t.bundle()).collect()
}

/// Register all four themes on `builder`.
///
/// With the `pdf` and `pdf-fonts` features (native), the
/// [`default_fallback_fonts`] are also added as engine fonts
/// (`with_font_bytes`), so `render_pdf_with_theme(asset, "simple" | "report")`
/// finds every font it names without host fonts. Engine fonts apply to all
/// themes; to scope the fonts to one theme instead, register a bundle passed
/// through [`with_fallback_fonts`].
pub fn register_default_themes(builder: RenderEngineBuilder) -> RenderEngineBuilder {
    let builder = default_themes()
        .into_iter()
        .fold(builder, RenderEngineBuilder::with_theme_bundle);
    #[cfg(all(feature = "pdf", feature = "pdf-fonts", not(target_arch = "wasm32")))]
    let builder = default_fallback_fonts()
        .iter()
        .fold(builder, |b, font| b.with_font_bytes(font.to_vec()));
    builder
}

/// The `themes/` directory of this crate's sources, for copying a theme as
/// the starting point of a custom one (load the copy with
/// `RenderEngineBuilder::with_themes_dir`). It exists wherever the crate
/// sources do (a checkout or the Cargo registry), not in a deployed binary.
#[cfg(not(target_arch = "wasm32"))]
pub fn themes_dir() -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("themes")
}

/// The embedded open-source fonts (`pdf-fonts` feature), as static
/// TTF/OTF bytes from the `typst-assets` crate:
///
/// - Libertinus Serif (Regular, Italic, Semibold, Bold and their italics),
///   SIL Open Font License 1.1;
/// - New Computer Modern 10 (Regular, Italic, Bold, Bold Italic) and New
///   Computer Modern Math, GUST Font License;
/// - DejaVu Sans Mono (Regular, Oblique, Bold, Bold Oblique), Bitstream Vera
///   license (public-domain DejaVu changes).
///
/// Pass them to `RenderEngineBuilder::with_font_bytes` or
/// `compile_pdf_with_fonts`, or put them in a theme with
/// [`with_fallback_fonts`].
#[cfg(feature = "pdf-fonts")]
pub fn default_fallback_fonts() -> &'static [&'static [u8]] {
    static FONTS: std::sync::OnceLock<Vec<&'static [u8]>> = std::sync::OnceLock::new();
    FONTS.get_or_init(|| typst_assets::fonts().collect())
}

/// `bundle` with [`default_fallback_fonts`] added to its Typst set (if it
/// has one), so `render_pdf_with_theme` uses them for this theme only.
#[cfg(feature = "pdf-fonts")]
pub fn with_fallback_fonts(mut bundle: ThemeBundle) -> ThemeBundle {
    if let Some(set) = bundle.typst.as_mut() {
        set.fonts
            .extend(default_fallback_fonts().iter().map(|f| f.to_vec()));
    }
    bundle
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_match_the_embedded_themes() {
        let names: Vec<_> = default_themes()
            .iter()
            .map(|b| b.name().to_string())
            .collect();
        assert_eq!(names, THEME_NAMES);
        for name in HTML_THEMES {
            let t = theme(name).unwrap();
            assert!(t.html.is_some() && t.typst.is_none(), "{name}");
        }
        for name in PDF_THEMES {
            let t = theme(name).unwrap();
            assert!(t.typst.is_some() && t.html.is_none(), "{name}");
        }
        assert!(theme("nope").is_none());
        assert_eq!(paper(), theme("paper").unwrap());
        assert_eq!(docs(), theme("docs").unwrap());
        assert_eq!(simple(), theme("simple").unwrap());
        assert_eq!(report(), theme("report").unwrap());
    }

    #[test]
    fn chains_list_parents_first() {
        let names = |n: &str| -> Vec<String> {
            theme_chain(n)
                .iter()
                .map(|b| b.name().to_string())
                .collect()
        };
        assert_eq!(names("docs"), ["paper", "docs"]);
        assert_eq!(names("report"), ["simple", "report"]);
        assert_eq!(names("paper"), ["paper"]);
        assert!(names("nope").is_empty());
    }

    #[test]
    fn embedded_files_are_classified_like_from_dir() {
        let p = paper();
        let html = p.html.as_ref().unwrap();
        assert!(
            html.page
                .as_ref()
                .unwrap()
                .contains("extends \"base.html.jinja\"")
        );
        assert_eq!(
            html.templates.keys().collect::<Vec<_>>(),
            [
                "base.html.jinja",
                "partials/footer.html.jinja",
                "partials/header.html.jinja"
            ]
        );
        assert_eq!(html.assets.css.len(), 1);
        let d = docs();
        assert_eq!(d.manifest.extends.as_deref(), Some("paper"));
        assert_eq!(d.html.as_ref().unwrap().assets.js.len(), 1);
        let r = report();
        assert_eq!(r.typst.as_ref().unwrap().assets.preamble.len(), 1);
        assert!(r.typst.as_ref().unwrap().fonts.is_empty());
    }

    #[cfg(feature = "pdf-fonts")]
    #[test]
    fn fallback_fonts_are_embedded_once_and_scoped_to_typst_sets() {
        let fonts = default_fallback_fonts();
        assert_eq!(fonts.len(), typst_assets::fonts().count());
        assert!(std::ptr::eq(fonts, default_fallback_fonts()));
        assert_eq!(
            with_fallback_fonts(simple()).typst.unwrap().fonts.len(),
            fonts.len()
        );
        // HTML-only themes are returned unchanged.
        assert_eq!(with_fallback_fonts(paper()), paper());
    }
}
