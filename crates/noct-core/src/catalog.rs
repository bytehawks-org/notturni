//! List of the modules compiled into the binary, for administration (enable and disable).

use serde::Serialize;

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct ModuleInfo {
    pub name: String,
    pub version: String,
    /// `core` (always active) or `optional`.
    pub kind: String,
    pub description: String,
    pub requires: Vec<String>,
    pub default_enabled: bool,
}

impl ModuleInfo {
    pub fn is_core(&self) -> bool {
        self.kind == "core"
    }
}
