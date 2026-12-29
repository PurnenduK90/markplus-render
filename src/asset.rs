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

//! MarkPlus AST `v2.0` wire-format types owned directly by `markplus_render`.
//!
//! Defining [`SchemaVersion`] and [`SiteAsset`] here keeps `markplus_render`
//! completely independent of any specific parser crate while respecting the
//! fixed `markplus-ast.v2.0.schema.json` contract.

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::error::RenderError;

/// Schema version tag embedded in every compiled MarkPlus [`SiteAsset`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SchemaVersion {
    pub major: u32,
    pub minor: u32,
}

/// Wire-format document container consumed by [`crate::RenderEngine`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SiteAsset {
    /// AST wire schema version (`major == 2, minor == 0`).
    pub schema: SchemaVersion,
    /// Optional parsed YAML frontmatter metadata object (`null` / absent if omitted).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub meta: Option<Value>,
    /// Ordered top-level MarkPlus block nodes.
    pub ast: Vec<Value>,
    /// Optional document-level data added after parsing, such as by the expand plugins of `markplus`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub plugin_data: Option<Map<String, Value>>,
}

impl SiteAsset {
    /// Supported AST major/minor wire format version (`v2.0`).
    pub const SCHEMA_MAJOR: u32 = 2;
    pub const SCHEMA_MINOR: u32 = 0;

    /// Construct a `v2.0` [`SiteAsset`] from optional frontmatter metadata and AST blocks.
    pub fn new(meta: Option<Value>, ast: Vec<Value>) -> Self {
        Self {
            schema: SchemaVersion {
                major: Self::SCHEMA_MAJOR,
                minor: Self::SCHEMA_MINOR,
            },
            meta,
            ast,
            plugin_data: None,
        }
    }

    /// Attach or replace document-level `plugin_data`.
    pub fn with_plugin_data(mut self, plugin_data: Map<String, Value>) -> Self {
        self.plugin_data = Some(plugin_data);
        self
    }

    /// Parse a JSON string into [`SiteAsset`] and verify schema major version `2`.
    pub fn from_json_str(json_str: &str) -> Result<Self, RenderError> {
        let asset: Self = serde_json::from_str(json_str)?;
        asset.validate_schema()?;
        Ok(asset)
    }

    /// Convert a [`serde_json::Value`] into [`SiteAsset`] and verify schema major version `2`.
    pub fn from_json_value(value: Value) -> Result<Self, RenderError> {
        let asset: Self = serde_json::from_value(value)?;
        asset.validate_schema()?;
        Ok(asset)
    }

    /// Verify that `self.schema.major` matches [`Self::SCHEMA_MAJOR`] (`2`).
    pub fn validate_schema(&self) -> Result<(), RenderError> {
        if self.schema.major != Self::SCHEMA_MAJOR {
            return Err(RenderError::InvalidContext(format!(
                "unsupported AST schema version {}.{} (expected major version {})",
                self.schema.major,
                self.schema.minor,
                Self::SCHEMA_MAJOR
            )));
        }
        Ok(())
    }

    /// Serialize to compact wire JSON.
    pub fn to_json(&self) -> Result<String, RenderError> {
        Ok(serde_json::to_string(self)?)
    }

    /// Serialize to pretty-printed JSON.
    pub fn to_json_pretty(&self) -> Result<String, RenderError> {
        Ok(serde_json::to_string_pretty(self)?)
    }
}
