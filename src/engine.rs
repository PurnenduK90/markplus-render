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

use minijinja::Environment;
use serde_json::{Map, Value};
use std::borrow::Cow;
use std::collections::HashMap;
#[cfg(not(target_arch = "wasm32"))]
use std::path::Path;

use crate::error::RenderError;
use crate::plugin::PluginRegistry;
use crate::target::Target;
use crate::theme::{DEFAULT_THEME, ThemeBundle, ThemeRegistry, template_name};

pub struct RenderEngine {
    pub(crate) env: Environment<'static>,
    /// Plugins rendering their own nodes on top of the theme.
    pub(crate) plugins: PluginRegistry,
    /// Themes providing pages and basic styling.
    pub(crate) themes: ThemeRegistry,
    /// Engine-level `theme` variable overrides (highest precedence).
    pub(crate) theme_vars: Map<String, Value>,
    #[cfg(all(feature = "pdf", not(target_arch = "wasm32")))]
    pub(crate) allow_remote_packages: bool,
    /// Fonts from `with_font_bytes`, parsed once.
    #[cfg(all(feature = "pdf", not(target_arch = "wasm32")))]
    pub(crate) fonts: Vec<typst::text::Font>,
    /// Each theme's Typst fonts (along its `extends` chain), parsed once.
    #[cfg(all(feature = "pdf", not(target_arch = "wasm32")))]
    pub(crate) theme_fonts: HashMap<String, Vec<typst::text::Font>>,
}

#[derive(Default)]
pub struct RenderEngineBuilder {
    pub(crate) plugins: PluginRegistry,
    pub(crate) themes: ThemeRegistry,
    theme_vars: Map<String, Value>,
    /// First error from an eager builder step (e.g. loading a themes dir),
    /// reported by `build`.
    deferred_error: Option<RenderError>,
    #[cfg(not(target_arch = "wasm32"))]
    templates_dir: Option<String>,
    #[cfg(all(feature = "pdf", not(target_arch = "wasm32")))]
    allow_remote_packages: bool,
    #[cfg(all(feature = "pdf", not(target_arch = "wasm32")))]
    fonts: Vec<Vec<u8>>,
}

impl RenderEngineBuilder {
    pub fn new() -> Self {
        Self::default()
    }

    /// Load page templates from `path` (all files, recursively, named by
    /// their relative path) for the template-name API (`render_html`, ...).
    #[cfg(not(target_arch = "wasm32"))]
    pub fn with_templates(mut self, path: &Path) -> Self {
        self.templates_dir = Some(path.to_string_lossy().into_owned());
        self
    }

    /// Register a theme, replacing any registered theme of the same name
    /// (including the built-in `default`).
    pub fn with_theme_bundle(mut self, bundle: ThemeBundle) -> Self {
        self.themes.register(bundle);
        self
    }

    /// Load every theme under `path` (`<path>/<name>/theme.toml`, see
    /// [`crate::theme`] for the layout). Themes are registered in call order
    /// with [`with_theme_bundle`](Self::with_theme_bundle), later ones
    /// replacing earlier ones of the same name; a load error is reported by
    /// `build`.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn with_themes_dir(mut self, path: impl AsRef<Path>) -> Self {
        if let Err(e) = self.themes.load_dir(path.as_ref()) {
            self.deferred_error.get_or_insert(e);
        }
        self
    }

    /// Override the `theme` template variable `key` for every page, above the
    /// theme's defaults and the document's `meta.theme` table.
    pub fn with_theme_variable(mut self, key: impl Into<String>, value: impl Into<Value>) -> Self {
        self.theme_vars.insert(key.into(), value.into());
        self
    }

    /// Add a font (TTF/OTF/TTC/OTC bytes) for PDF compilation. Engine fonts
    /// take precedence over theme fonts, which take precedence over system
    /// fonts. Invalid font data is reported by `build`.
    #[cfg(all(feature = "pdf", not(target_arch = "wasm32")))]
    pub fn with_font_bytes(mut self, bytes: Vec<u8>) -> Self {
        self.fonts.push(bytes);
        self
    }

    /// Allow Typst's package resolver to fetch remote `@preview` / `@local`
    /// packages during PDF compilation.
    ///
    /// Disabled (`false`) by default so untrusted documents cannot trigger
    /// outbound network requests while compiling PDFs.
    #[cfg(all(feature = "pdf", not(target_arch = "wasm32")))]
    pub fn with_remote_packages(mut self, allow: bool) -> Self {
        self.allow_remote_packages = allow;
        self
    }

    /// Build the engine, loading page templates from the `with_templates`
    /// directory (default `templates/`, skipped if missing).
    #[cfg(not(target_arch = "wasm32"))]
    pub fn build(self) -> Result<RenderEngine, RenderError> {
        let dir = self.templates_dir.as_deref().unwrap_or("templates");
        let base = Path::new(dir);

        let mut env = Environment::new();
        if base.exists() {
            let mut files = Vec::new();
            collect_files_recursive(base, &mut files)
                .map_err(|e| RenderError::Io(e.to_string()))?;
            for entry in files {
                let rel = entry
                    .strip_prefix(base)
                    .map_err(|e| RenderError::TemplateRender(e.to_string()))?;
                let name = rel.to_string_lossy().replace('\\', "/");
                let content = std::fs::read_to_string(&entry)
                    .map_err(|e| RenderError::Io(format!("failed to read {:?}: {}", entry, e)))?;
                env.add_template_owned(name, content)
                    .map_err(|e| RenderError::TemplateRender(e.to_string()))?;
            }
        }

        self.finish(env)
    }

    /// Build the engine with in-memory page templates (`name -> source`).
    pub fn build_with_templates(
        self,
        templates: HashMap<String, String>,
    ) -> Result<RenderEngine, RenderError> {
        let mut env = Environment::new();
        for (name, content) in templates {
            env.add_template_owned(name, content)
                .map_err(|e| RenderError::TemplateRender(e.to_string()))?;
        }
        self.finish(env)
    }

    fn finish(mut self, mut env: Environment<'static>) -> Result<RenderEngine, RenderError> {
        if let Some(e) = self.deferred_error.take() {
            return Err(e);
        }
        if !self.themes.contains(DEFAULT_THEME) {
            self.themes.register(ThemeBundle::builtin_default());
        }

        env.set_path_join_callback(join_theme_path);
        register_theme_templates(&mut env, &self.themes)?;
        crate::filters::register_filters(&mut env);

        #[cfg(all(feature = "pdf", not(target_arch = "wasm32")))]
        let (fonts, theme_fonts) = {
            let mut fonts = Vec::new();
            for bytes in &self.fonts {
                fonts.extend(crate::pdf::parse_fonts(bytes)?);
            }
            let mut theme_fonts = HashMap::new();
            for name in self.themes.names() {
                let mut parsed = Vec::new();
                for bytes in self.themes.fonts(name)? {
                    parsed.extend(crate::pdf::parse_fonts(bytes)?);
                }
                if !parsed.is_empty() {
                    theme_fonts.insert(name.to_string(), parsed);
                }
            }
            (fonts, theme_fonts)
        };

        Ok(RenderEngine {
            env,
            plugins: self.plugins,
            themes: self.themes,
            theme_vars: self.theme_vars,
            #[cfg(all(feature = "pdf", not(target_arch = "wasm32")))]
            allow_remote_packages: self.allow_remote_packages,
            #[cfg(all(feature = "pdf", not(target_arch = "wasm32")))]
            fonts,
            #[cfg(all(feature = "pdf", not(target_arch = "wasm32")))]
            theme_fonts,
        })
    }
}

/// Add every theme's resolved templates under `@<theme>/<target>/<path>`.
fn register_theme_templates(
    env: &mut Environment<'static>,
    themes: &ThemeRegistry,
) -> Result<(), RenderError> {
    for bundle in themes.list() {
        let name = bundle.name();
        // Validate the chain even for themes without sets.
        let chain = themes.chain(name)?;
        for target in Target::ALL {
            if chain.iter().all(|b| b.set(target).is_none()) {
                continue;
            }
            let resolved = themes.resolve(name, target)?;
            for (path, source) in resolved.templates {
                env.add_template_owned(template_name(name, target, &path), source)
                    .map_err(|e| {
                        RenderError::TemplateRender(format!("theme `{name}` ({path}): {e}"))
                    })?;
            }
        }
    }
    Ok(())
}

/// Resolve relative template names used inside a theme template
/// (`@<theme>/<target>/...`) within the same theme set; anything else is
/// left unchanged.
fn join_theme_path<'s>(name: &'s str, parent: &'s str) -> Cow<'s, str> {
    if name.starts_with('@') {
        return Cow::Borrowed(name);
    }
    if let Some(rest) = parent.strip_prefix('@') {
        let mut parts = rest.splitn(3, '/');
        if let (Some(theme), Some(target), Some(_)) = (parts.next(), parts.next(), parts.next()) {
            return Cow::Owned(format!("@{theme}/{target}/{name}"));
        }
    }
    Cow::Borrowed(name)
}

#[cfg(not(target_arch = "wasm32"))]
fn collect_files_recursive(dir: &Path, out: &mut Vec<std::path::PathBuf>) -> std::io::Result<()> {
    for entry in std::fs::read_dir(dir)? {
        let entry = entry?;
        let path = entry.path();
        if path.is_dir() {
            collect_files_recursive(&path, out)?;
        } else if path.is_file() {
            out.push(path);
        }
    }
    Ok(())
}

impl RenderEngine {
    pub fn builder() -> RenderEngineBuilder {
        RenderEngineBuilder::new()
    }

    /// The engine's themes, including the built-in `default`.
    pub fn themes(&self) -> &ThemeRegistry {
        &self.themes
    }
}

#[cfg(test)]
mod tests {
    use super::join_theme_path;

    #[test]
    fn theme_paths_join_within_the_theme_set() {
        assert_eq!(
            join_theme_path("nav.html.jinja", "@paper/html/page.html.jinja"),
            "@paper/html/nav.html.jinja"
        );
        assert_eq!(
            join_theme_path(
                "@default/html/page.html.jinja",
                "@paper/html/page.html.jinja"
            ),
            "@default/html/page.html.jinja"
        );
        assert_eq!(join_theme_path("a.jinja", "default/b.jinja"), "a.jinja");
        assert_eq!(join_theme_path("a.jinja", "@broken"), "a.jinja");
    }
}
