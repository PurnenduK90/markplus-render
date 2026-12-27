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

//! Themes: the page template and basic-element styling, one set per
//! [`Target`].
//!
//! A [`ThemeBundle`] is a [`ThemeManifest`] (parsed from `theme.toml`) plus an
//! optional [`ThemeSet`] for [`Target::Html`] and one for [`Target::Typst`]
//! (PDF is the Typst target compiled). Plugins add their own [`Assets`] on top
//! of the theme's: on a page, theme assets come first, then plugin assets.
//!
//! # Directory layout
//!
//! ```text
//! <themes_dir>/
//! └── <name>/
//!     ├── theme.toml              name, description, version, extends, [variables]
//!     ├── html/
//!     │   ├── page.html.jinja     page template (required unless inherited)
//!     │   ├── **/*.jinja          partials, namespaced per theme
//!     │   ├── **/*.css            -> assets.css (sorted by path)
//!     │   └── **/*.js             -> assets.js  (sorted by path)
//!     └── typst/
//!         ├── page.typ.jinja      page template (required unless inherited)
//!         ├── **/*.jinja          partials, namespaced per theme
//!         ├── **/*.typ            -> assets.preamble (sorted by path)
//!         └── fonts/*.{ttf,otf,ttc,otc}   font bytes for PDF compilation
//! ```
//!
//! Other files are ignored. The built-in `default` theme
//! ([`ThemeBundle::builtin_default`]) follows this layout under `themes/default/`
//! in the crate and is embedded, so an engine works with no directories at all.
//!
//! # Template names
//!
//! Theme templates live in the engine's MiniJinja environment under
//! `@<theme>/<target>/<path>`, e.g. `@default/html/page.html.jinja` or
//! `@paper/typst/partials/title.typ.jinja`, so two themes never collide.
//! Inside a theme template, a relative name in `include` / `extends` /
//! `import` resolves within the same theme set; names starting with `@` are
//! absolute (e.g. `{% extends "@default/html/page.html.jinja" %}`).
//!
//! # Inheritance (`extends`)
//!
//! A theme may name a parent in `extends`. Resolution walks the chain
//! parent-first: variables are merged (child keys win), templates are merged
//! (a child file replaces the parent's file of the same path, including the
//! page), assets are the parent's followed by the child's, and fonts are
//! concatenated. A missing set for a target is inherited from the parent.
//!
//! # Variables
//!
//! The page template receives the merged variables as `theme`, in this
//! order (later wins, key by key): `[variables]` of the theme chain, then the
//! document's front-matter `theme:` table (`meta.theme`, only when it is a
//! table; a string there is left to the caller, e.g. to pick a theme name),
//! then engine-level overrides
//! ([`RenderEngineBuilder::with_theme_variable`](crate::RenderEngineBuilder::with_theme_variable)).

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::error::RenderError;
use crate::target::{Assets, Target};

/// Name of the built-in theme, also used by the template-name rendering API
/// (`render_html(asset, template_name)` and friends) for variables and assets.
pub const DEFAULT_THEME: &str = "default";

const MAX_EXTENDS_DEPTH: usize = 16;

/// Metadata and variable defaults of a theme, parsed from `theme.toml`.
///
/// ```toml
/// name = "paper"
/// description = "A clean article theme"
/// version = "1.0.0"
/// extends = "default"        # optional parent theme
///
/// [variables]
/// accent = "#1565c0"
/// ```
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ThemeManifest {
    /// Theme name; defaults to the directory name when loaded from disk.
    pub name: String,
    pub description: String,
    pub version: String,
    /// Optional parent theme this one builds on.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub extends: Option<String>,
    /// Default values for the `theme` template variable.
    pub variables: Map<String, Value>,
}

impl ThemeManifest {
    /// A manifest with only a name.
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            ..Self::default()
        }
    }

    /// Parse a `theme.toml` document.
    pub fn from_toml_str(src: &str) -> Result<Self, RenderError> {
        toml::from_str(src)
            .map_err(|e| RenderError::InvalidContext(format!("invalid theme.toml: {e}")))
    }

    /// Set a variable default.
    pub fn with_variable(mut self, key: impl Into<String>, value: impl Into<Value>) -> Self {
        self.variables.insert(key.into(), value.into());
        self
    }

    /// Set the parent theme.
    pub fn with_extends(mut self, parent: impl Into<String>) -> Self {
        self.extends = Some(parent.into());
        self
    }
}

/// What a theme provides for one [`Target`].
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ThemeSet {
    /// Page template source (`page.html.jinja` / `page.typ.jinja`); `None`
    /// inherits the parent theme's page.
    pub page: Option<String>,
    /// Extra templates and partials, keyed by path relative to the set
    /// (e.g. `partials/nav.html.jinja`).
    pub templates: BTreeMap<String, String>,
    /// HTML `css` / `js`, or the Typst `preamble`.
    pub assets: Assets,
    /// Font files (TTF/OTF/TTC/OTC bytes) for PDF compilation; Typst only.
    pub fonts: Vec<Vec<u8>>,
}

impl ThemeSet {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn with_page(mut self, source: impl Into<String>) -> Self {
        self.page = Some(source.into());
        self
    }

    pub fn with_template(mut self, name: impl Into<String>, source: impl Into<String>) -> Self {
        self.templates.insert(name.into(), source.into());
        self
    }

    pub fn with_assets(mut self, assets: Assets) -> Self {
        self.assets.extend(&assets);
        self
    }

    pub fn with_font(mut self, bytes: Vec<u8>) -> Self {
        self.fonts.push(bytes);
        self
    }
}

/// A theme: its manifest plus one optional [`ThemeSet`] per [`Target`].
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ThemeBundle {
    pub manifest: ThemeManifest,
    pub html: Option<ThemeSet>,
    pub typst: Option<ThemeSet>,
}

impl ThemeBundle {
    pub fn new(manifest: ThemeManifest) -> Self {
        Self {
            manifest,
            html: None,
            typst: None,
        }
    }

    /// Set (replace) the set for `target`.
    pub fn with_set(mut self, target: Target, set: ThemeSet) -> Self {
        *self.slot(target) = Some(set);
        self
    }

    pub fn name(&self) -> &str {
        &self.manifest.name
    }

    pub fn set(&self, target: Target) -> Option<&ThemeSet> {
        match target {
            Target::Html => self.html.as_ref(),
            Target::Typst => self.typst.as_ref(),
        }
    }

    fn slot(&mut self, target: Target) -> &mut Option<ThemeSet> {
        match target {
            Target::Html => &mut self.html,
            Target::Typst => &mut self.typst,
        }
    }

    /// The built-in `default` theme, embedded in the crate.
    pub fn builtin_default() -> Self {
        crate::themes::builtin_default()
    }

    /// Load a theme from `dir` (see the module docs for the layout).
    #[cfg(not(target_arch = "wasm32"))]
    pub fn from_dir(dir: &std::path::Path) -> Result<Self, RenderError> {
        let toml_path = dir.join("theme.toml");
        let src = std::fs::read_to_string(&toml_path)
            .map_err(|e| RenderError::Io(format!("failed to read {toml_path:?}: {e}")))?;
        let mut manifest = ThemeManifest::from_toml_str(&src).map_err(|e| match e {
            RenderError::InvalidContext(msg) => {
                RenderError::InvalidContext(format!("{}: {msg}", toml_path.display()))
            }
            other => other,
        })?;
        if manifest.name.is_empty() {
            manifest.name = dir
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default();
        }
        let mut bundle = Self::new(manifest);
        for target in Target::ALL {
            let sub = dir.join(target.as_str());
            if sub.is_dir() {
                *bundle.slot(target) = Some(fs_load::load_set(&sub, target)?);
            }
        }
        Ok(bundle)
    }
}

/// What a file in a theme's `html/` or `typst/` directory is for. The same
/// rules apply to themes on disk and to the embedded ones.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum FileKind {
    Page,
    Template,
    Css,
    Js,
    Preamble,
    Font,
}

impl FileKind {
    /// The kind of `path` (relative to the target's directory), or `None` for
    /// a file themes do not use.
    pub(crate) fn of(target: Target, path: &str) -> Option<Self> {
        if path == page_file(target) {
            return Some(Self::Page);
        }
        let ext = path.rsplit_once('.')?.1.to_ascii_lowercase();
        match (target, ext.as_str()) {
            (_, "jinja") => Some(Self::Template),
            (Target::Html, "css") => Some(Self::Css),
            (Target::Html, "js") => Some(Self::Js),
            (Target::Typst, "typ") => Some(Self::Preamble),
            (Target::Typst, "ttf" | "otf" | "ttc" | "otc") => Some(Self::Font),
            _ => None,
        }
    }
}

impl ThemeSet {
    /// Add one file, already classified by [`FileKind::of`]. Assets keep the
    /// order in which they are added.
    pub(crate) fn add_file(
        &mut self,
        kind: FileKind,
        path: &str,
        bytes: Vec<u8>,
    ) -> Result<(), std::string::FromUtf8Error> {
        if kind == FileKind::Font {
            self.fonts.push(bytes);
            return Ok(());
        }
        let text = String::from_utf8(bytes)?;
        match kind {
            FileKind::Page => self.page = Some(text),
            FileKind::Template => {
                self.templates.insert(path.to_string(), text);
            }
            FileKind::Css => self.assets.push_css(text),
            FileKind::Js => self.assets.push_js(text),
            FileKind::Preamble => self.assets.push_preamble(text),
            FileKind::Font => unreachable!("handled above"),
        }
        Ok(())
    }
}

/// File name of a set's page template.
pub fn page_file(target: Target) -> &'static str {
    match target {
        Target::Html => "page.html.jinja",
        Target::Typst => "page.typ.jinja",
    }
}

/// MiniJinja name of a theme template: `@<theme>/<target>/<path>`.
pub fn template_name(theme: &str, target: Target, path: &str) -> String {
    format!("@{theme}/{}/{path}", target.as_str())
}

/// Assets for a page: the theme's first, then the body's plugin assets,
/// deduplicated (see [`Assets::extend`]).
pub fn page_assets(theme: &Assets, plugins: &Assets) -> Assets {
    let mut out = theme.clone();
    out.extend(plugins);
    out
}

/// The `theme` template variable: `defaults`, overridden by the document's
/// `meta.theme` table (if `meta.theme` is a table), overridden by
/// `overrides`. Merging is shallow, key by key.
pub fn merge_variables(
    defaults: &Map<String, Value>,
    meta: Option<&Value>,
    overrides: &Map<String, Value>,
) -> Map<String, Value> {
    let mut out = defaults.clone();
    if let Some(Value::Object(doc)) = meta.and_then(|m| m.get("theme")) {
        out.extend(doc.iter().map(|(k, v)| (k.clone(), v.clone())));
    }
    out.extend(overrides.iter().map(|(k, v)| (k.clone(), v.clone())));
    out
}

/// A theme set with its `extends` chain applied.
#[derive(Debug, Clone, PartialEq)]
pub struct ResolvedTheme {
    pub name: String,
    pub target: Target,
    /// All templates, including the page under [`page_file`], keyed by
    /// path relative to the set.
    pub templates: BTreeMap<String, String>,
    pub assets: Assets,
    /// Manifest variable defaults of the chain (child wins).
    pub variables: Map<String, Value>,
}

impl ResolvedTheme {
    /// MiniJinja name of the page template.
    pub fn page_template(&self) -> String {
        template_name(&self.name, self.target, page_file(self.target))
    }
}

/// Themes registered on one engine, keyed by name.
#[derive(Debug, Clone, Default)]
pub struct ThemeRegistry {
    themes: BTreeMap<String, ThemeBundle>,
}

impl ThemeRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    /// Register `bundle`, replacing (and returning) a theme of the same name.
    pub fn register(&mut self, bundle: ThemeBundle) -> Option<ThemeBundle> {
        self.themes.insert(bundle.name().to_string(), bundle)
    }

    pub fn get(&self, name: &str) -> Option<&ThemeBundle> {
        self.themes.get(name)
    }

    pub fn contains(&self, name: &str) -> bool {
        self.themes.contains_key(name)
    }

    /// Registered themes, sorted by name.
    pub fn list(&self) -> impl Iterator<Item = &ThemeBundle> {
        self.themes.values()
    }

    /// Registered theme names, sorted.
    pub fn names(&self) -> Vec<&str> {
        self.themes.keys().map(String::as_str).collect()
    }

    pub fn len(&self) -> usize {
        self.themes.len()
    }

    pub fn is_empty(&self) -> bool {
        self.themes.is_empty()
    }

    /// Load and register every `<dir>/<name>/` that contains a `theme.toml`,
    /// in name order. Returns the registered theme names.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn load_dir(&mut self, dir: &std::path::Path) -> Result<Vec<String>, RenderError> {
        let mut subdirs: Vec<_> = std::fs::read_dir(dir)
            .map_err(|e| RenderError::Io(format!("failed to read themes dir {dir:?}: {e}")))?
            .filter_map(|e| e.ok().map(|e| e.path()))
            .filter(|p| p.join("theme.toml").is_file())
            .collect();
        subdirs.sort();
        let mut names = Vec::new();
        for sub in subdirs {
            let bundle = ThemeBundle::from_dir(&sub)?;
            names.push(bundle.name().to_string());
            self.register(bundle);
        }
        Ok(names)
    }

    /// The `extends` chain of `name`, parent-first (the theme itself last).
    pub fn chain(&self, name: &str) -> Result<Vec<&ThemeBundle>, RenderError> {
        let mut chain = Vec::new();
        let mut current = Some(name);
        while let Some(n) = current {
            if chain.len() >= MAX_EXTENDS_DEPTH
                || chain.iter().any(|b: &&ThemeBundle| b.name() == n)
            {
                return Err(RenderError::InvalidContext(format!(
                    "theme `{name}`: `extends` cycle or chain too deep at `{n}`"
                )));
            }
            let bundle = self.get(n).ok_or_else(|| {
                RenderError::InvalidContext(if n == name {
                    format!("unknown theme `{name}`")
                } else {
                    format!("theme `{name}` extends unknown theme `{n}`")
                })
            })?;
            chain.push(bundle);
            current = bundle.manifest.extends.as_deref();
        }
        chain.reverse();
        Ok(chain)
    }

    /// Resolve theme `name` for `target`, applying its `extends` chain.
    ///
    /// Fails if the theme is unknown, its chain is broken, or no theme in the
    /// chain has a page template for `target`.
    pub fn resolve(&self, name: &str, target: Target) -> Result<ResolvedTheme, RenderError> {
        let mut resolved = ResolvedTheme {
            name: name.to_string(),
            target,
            templates: BTreeMap::new(),
            assets: Assets::default(),
            variables: Map::new(),
        };
        for bundle in self.chain(name)? {
            resolved.variables.extend(bundle.manifest.variables.clone());
            if let Some(set) = bundle.set(target) {
                resolved.templates.extend(set.templates.clone());
                if let Some(page) = &set.page {
                    resolved
                        .templates
                        .insert(page_file(target).to_string(), page.clone());
                }
                resolved.assets.extend(&set.assets);
            }
        }
        if !resolved.templates.contains_key(page_file(target)) {
            return Err(RenderError::InvalidContext(format!(
                "theme `{name}` has no {} page template",
                target.as_str()
            )));
        }
        Ok(resolved)
    }

    /// Font bytes of `name`'s Typst sets along its chain, parent-first.
    pub fn fonts(&self, name: &str) -> Result<Vec<&[u8]>, RenderError> {
        Ok(self
            .chain(name)?
            .into_iter()
            .filter_map(|b| b.set(Target::Typst))
            .flat_map(|s| s.fonts.iter().map(Vec::as_slice))
            .collect())
    }
}

#[cfg(not(target_arch = "wasm32"))]
mod fs_load {
    use std::path::{Path, PathBuf};

    use super::{FileKind, ThemeSet};
    use crate::error::RenderError;
    use crate::target::Target;

    pub(super) fn load_set(dir: &Path, target: Target) -> Result<ThemeSet, RenderError> {
        let mut files = Vec::new();
        collect(dir, &mut files)?;
        let mut rel: Vec<(String, PathBuf)> = files
            .into_iter()
            .filter_map(|p| {
                let r = p
                    .strip_prefix(dir)
                    .ok()?
                    .to_string_lossy()
                    .replace('\\', "/");
                Some((r, p))
            })
            .collect();
        rel.sort();

        let mut set = ThemeSet::new();
        for (name, path) in rel {
            let Some(kind) = FileKind::of(target, &name) else {
                continue;
            };
            let err = |e: &dyn std::fmt::Display| {
                RenderError::Io(format!("failed to read {path:?}: {e}"))
            };
            let bytes = std::fs::read(&path).map_err(|e| err(&e))?;
            set.add_file(kind, &name, bytes).map_err(|e| err(&e))?;
        }
        Ok(set)
    }

    fn collect(dir: &Path, out: &mut Vec<PathBuf>) -> Result<(), RenderError> {
        let entries =
            std::fs::read_dir(dir).map_err(|e| RenderError::Io(format!("{dir:?}: {e}")))?;
        for entry in entries {
            let path = entry.map_err(|e| RenderError::Io(e.to_string()))?.path();
            if path.is_dir() {
                collect(&path, out)?;
            } else if path.is_file() {
                out.push(path);
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builtin_default_theme_is_complete() {
        let t = ThemeBundle::builtin_default();
        assert_eq!(t.name(), DEFAULT_THEME);
        assert_eq!(t.manifest.variables["lang"], "en");
        for target in Target::ALL {
            assert!(t.set(target).and_then(|s| s.page.as_ref()).is_some());
        }
        assert_eq!(t.html.as_ref().unwrap().assets.css.len(), 1);
        assert_eq!(t.typst.as_ref().unwrap().assets.preamble.len(), 1);
    }

    #[test]
    fn legacy_templates_match_the_builtin_pages() {
        // `templates/default/article.*` back the template-name API; keep them
        // identical to the built-in theme's pages (line endings aside, which
        // a Git checkout may change).
        let lf = |s: &str| s.replace("\r\n", "\n");
        assert_eq!(
            lf(include_str!("../templates/default/article.html.jinja")),
            lf(include_str!("../themes/default/html/page.html.jinja"))
        );
        assert_eq!(
            lf(include_str!("../templates/default/article.typ.jinja")),
            lf(include_str!("../themes/default/typst/page.typ.jinja"))
        );
    }

    #[test]
    fn resolve_applies_extends_chain() {
        let mut reg = ThemeRegistry::new();
        reg.register(
            ThemeBundle::new(
                ThemeManifest::new("base")
                    .with_variable("a", 1)
                    .with_variable("b", 1),
            )
            .with_set(
                Target::Html,
                ThemeSet::new()
                    .with_page("BASE")
                    .with_template("p.html.jinja", "base-p"),
            ),
        );
        let mut css = Assets::default();
        css.push_css("child.css");
        reg.register(
            ThemeBundle::new(
                ThemeManifest::new("child")
                    .with_extends("base")
                    .with_variable("b", 2),
            )
            .with_set(
                Target::Html,
                ThemeSet::new()
                    .with_template("p.html.jinja", "child-p")
                    .with_assets(css),
            ),
        );
        let r = reg.resolve("child", Target::Html).unwrap();
        assert_eq!(r.templates[page_file(Target::Html)], "BASE");
        assert_eq!(r.templates["p.html.jinja"], "child-p");
        assert_eq!(r.variables["a"], 1);
        assert_eq!(r.variables["b"], 2);
        assert_eq!(r.assets.css, ["child.css"]);
        assert_eq!(r.page_template(), "@child/html/page.html.jinja");
        assert_eq!(reg.chain("child").unwrap().len(), 2);
        assert_eq!(reg.names(), ["base", "child"]);

        let err = reg.resolve("child", Target::Typst).unwrap_err();
        assert!(err.to_string().contains("no typst page"), "{err}");
        assert!(reg.resolve("nope", Target::Html).is_err());
    }

    #[test]
    fn broken_chains_are_errors() {
        let mut reg = ThemeRegistry::new();
        reg.register(ThemeBundle::new(ThemeManifest::new("a").with_extends("b")));
        reg.register(ThemeBundle::new(ThemeManifest::new("b").with_extends("a")));
        reg.register(ThemeBundle::new(
            ThemeManifest::new("c").with_extends("missing"),
        ));
        assert!(reg.chain("a").unwrap_err().to_string().contains("cycle"));
        assert!(
            reg.chain("c")
                .unwrap_err()
                .to_string()
                .contains("extends unknown theme `missing`")
        );
        assert!(reg.fonts("c").is_err());
    }

    #[test]
    fn manifest_toml_errors_are_reported() {
        let err = ThemeManifest::from_toml_str("name = ").unwrap_err();
        assert!(err.to_string().contains("invalid theme.toml"), "{err}");
    }
}
