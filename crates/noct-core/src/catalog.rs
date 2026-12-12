//! List of the modules compiled into the binary, for administration (enable and disable).

use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};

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

/// Modules that `solo` mode turns off whatever their state: no route and no setting in use. They keep their
/// tables and their place in the catalog, but are never active.
pub const OFF_IN_SOLO: &[&str] = &["interests"];

impl ModuleInfo {
    pub fn is_core(&self) -> bool {
        self.kind == "core"
    }
}

/// Optional modules fixed by the operator (`NOCT_MODULES_ENABLED` / `NOCT_MODULES_DISABLED`), with what follows
/// from the dependencies: a module that an enabled one requires is enabled too, a module that requires a
/// disabled one is disabled too. These modules are reapplied at every start-up and cannot change from the web
/// UI. Error if a name is unknown, if a core module is disabled, or if the two lists contradict each other.
pub fn locked_modules(catalog: &[ModuleInfo], on: &[String], off: &[String]) -> Result<BTreeMap<String, bool>, String> {
    let by_name: BTreeMap<&str, &ModuleInfo> = catalog.iter().map(|m| (m.name.as_str(), m)).collect();
    for name in on.iter().chain(off) {
        if !by_name.contains_key(name.as_str()) {
            return Err(format!(
                "modulo sconosciuto `{name}` in NOCT_MODULES_ENABLED/NOCT_MODULES_DISABLED (disponibili: {})",
                by_name.keys().copied().collect::<Vec<_>>().join(", ")
            ));
        }
    }
    if let Some(core) = off.iter().find(|n| by_name[n.as_str()].is_core()) {
        return Err(format!("il modulo `{core}` è del core: non si può disattivare (NOCT_MODULES_DISABLED)"));
    }
    // dependencies of the enabled modules (transitive)
    let mut up: BTreeSet<&str> = BTreeSet::new();
    let mut todo: Vec<&str> = on.iter().map(String::as_str).collect();
    while let Some(n) = todo.pop() {
        if up.insert(n) {
            todo.extend(by_name.get(n).into_iter().flat_map(|m| m.requires.iter().map(String::as_str)));
        }
    }
    // modules that need a disabled one (transitive)
    let mut down: BTreeSet<&str> = BTreeSet::new();
    let mut todo: Vec<&str> = off.iter().map(String::as_str).collect();
    while let Some(n) = todo.pop() {
        if down.insert(n) {
            todo.extend(catalog.iter().filter(|m| m.requires.iter().any(|r| r == n)).map(|m| m.name.as_str()));
        }
    }
    let conflict: Vec<&str> = up.intersection(&down).copied().collect();
    if !conflict.is_empty() {
        return Err(format!(
            "NOCT_MODULES_ENABLED e NOCT_MODULES_DISABLED in conflitto per le dipendenze: {} \
             (richiesti da un modulo attivo e necessari a uno disattivato, o viceversa)",
            conflict.join(", ")
        ));
    }
    Ok(up
        .into_iter()
        .map(|n| (n, true))
        .chain(down.into_iter().map(|n| (n, false)))
        .filter(|(n, _)| by_name.get(n).is_some_and(|m| !m.is_core()))
        .map(|(n, on)| (n.to_string(), on))
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn m(name: &str, core: bool, requires: &[&str]) -> ModuleInfo {
        ModuleInfo {
            name: name.into(),
            version: "1".into(),
            kind: if core { "core" } else { "optional" }.into(),
            description: String::new(),
            requires: requires.iter().map(|r| r.to_string()).collect(),
            default_enabled: false,
        }
    }

    fn s(v: &[&str]) -> Vec<String> {
        v.iter().map(|x| x.to_string()).collect()
    }

    #[test]
    fn locked_modules_follow_the_dependencies() {
        let cat = [m("core", true, &[]), m("a", false, &["core"]), m("b", false, &["a"]), m("c", false, &["b"])];
        let l = locked_modules(&cat, &s(&["b"]), &[]).unwrap();
        assert_eq!(l, BTreeMap::from([("a".into(), true), ("b".into(), true)]));
        let l = locked_modules(&cat, &[], &s(&["a"])).unwrap();
        assert_eq!(l, BTreeMap::from([("a".into(), false), ("b".into(), false), ("c".into(), false)]));
        assert!(locked_modules(&cat, &s(&["c"]), &s(&["a"])).unwrap_err().contains("conflitto"));
        assert!(locked_modules(&cat, &[], &s(&["core"])).unwrap_err().contains("core"));
        assert!(locked_modules(&cat, &s(&["x"]), &[]).unwrap_err().contains("sconosciuto"));
        assert!(locked_modules(&cat, &[], &[]).unwrap().is_empty());
    }
}
