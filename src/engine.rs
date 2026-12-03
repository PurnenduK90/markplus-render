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
use std::collections::HashMap;
#[cfg(not(target_arch = "wasm32"))]
use std::path::Path;

use crate::error::RenderError;

pub struct RenderEngine {
    pub(crate) env: Environment<'static>,
    #[cfg(all(feature = "pdf", not(target_arch = "wasm32")))]
    pub(crate) allow_remote_packages: bool,
}

#[derive(Default)]
pub struct RenderEngineBuilder {
    #[cfg(not(target_arch = "wasm32"))]
    templates_dir: Option<String>,
    #[cfg(all(feature = "pdf", not(target_arch = "wasm32")))]
    allow_remote_packages: bool,
}

impl RenderEngineBuilder {
    pub fn new() -> Self {
        Self::default()
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub fn with_templates(mut self, path: &Path) -> Self {
        self.templates_dir = Some(path.to_string_lossy().into_owned());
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

        crate::filters::register_filters(&mut env);

        Ok(RenderEngine {
            env,
            #[cfg(all(feature = "pdf", not(target_arch = "wasm32")))]
            allow_remote_packages: self.allow_remote_packages,
        })
    }

    pub fn build_with_templates(
        self,
        templates: HashMap<String, String>,
    ) -> Result<RenderEngine, RenderError> {
        let mut env = Environment::new();
        for (name, content) in templates {
            env.add_template_owned(name, content)
                .map_err(|e| RenderError::TemplateRender(e.to_string()))?;
        }
        crate::filters::register_filters(&mut env);
        Ok(RenderEngine {
            env,
            #[cfg(all(feature = "pdf", not(target_arch = "wasm32")))]
            allow_remote_packages: self.allow_remote_packages,
        })
    }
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
}
