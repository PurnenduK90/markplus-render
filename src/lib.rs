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

//! # markplus_render
//!
//! Renderer for the MarkPlus ecosystem. Consumes a standalone AST `v2.0` [`SiteAsset`]
//! (matching `markplus-ast.v2.0.schema.json`) and produces:
//!
//! - **HTML** — via MiniJinja template (`*.html.jinja`) or raw body output
//! - **Typst source** — via MiniJinja template (`*.typ.jinja`) or raw Typst body
//! - **Markdown** — canonical AST-to-Markdown emission
//! - **PDF bytes** — Typst source compiled in-process on native (`--features pdf`)

pub mod asset;
pub mod blocks;
pub mod context;
pub mod engine;
pub mod error;
pub mod filters;
pub mod plugin;
pub mod postprocess;
pub mod render;

#[cfg(feature = "wasm")]
pub mod wasm;

pub use asset::{SchemaVersion, SiteAsset};
pub use engine::{RenderEngine, RenderEngineBuilder};
pub use error::RenderError;
pub use postprocess::{ImagePathRewriter, PostProcessPipeline, PostProcessor};
