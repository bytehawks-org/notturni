//! Consistency of the i18n catalogs (`locales/{it,en}.yml`) of every crate and module.
//!
//! Checks, without a database or network:
//! - `it.yml` and `en.yml` of each crate/module define the same key set;
//! - every `message` / `not_found` key in `api.toml` (values shaped like `a.b_c`) exists
//!   in that crate/module catalog;
//! - every `tr!("key")` literal in `src/**/*.rs` exists in the catalog of its crate/module.
//!
//! The catalog format is a flat YAML file: a top-level `prefix:` line followed by
//! two-space indented `name: "value"` lines, flattened to `prefix.name`.

use std::{
    collections::BTreeSet,
    fs,
    path::{Path, PathBuf},
};

/// Repository root, from `bins/noct-api`.
fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..").canonicalize().expect("radice del repository")
}

/// Crate and module directories that own a `locales/` catalog, sorted.
fn catalog_dirs(root: &Path) -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    for parent in ["crates", "modules"] {
        let Ok(entries) = fs::read_dir(root.join(parent)) else { continue };
        for entry in entries.flatten() {
            if entry.path().join("locales").is_dir() {
                dirs.push(entry.path());
            }
        }
    }
    dirs.sort();
    dirs
}

/// Flattened keys of one catalog file (`prefix.name` for each two-space child line).
fn catalog_keys(path: &Path) -> BTreeSet<String> {
    let text = fs::read_to_string(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    let mut prefix = String::new();
    let mut keys = BTreeSet::new();
    for line in text.lines() {
        if line.trim().is_empty() || line.trim_start().starts_with('#') {
            continue;
        }
        if !line.starts_with(' ') {
            prefix = line.trim_end().trim_end_matches(':').to_string();
            continue;
        }
        // Only direct children; deeper lines are folded values, not keys.
        if let Some(rest) = line.strip_prefix("  ") {
            if rest.starts_with(' ') {
                continue;
            }
            if let Some((name, _)) = rest.split_once(':') {
                keys.insert(format!("{prefix}.{}", name.trim().trim_matches('"')));
            }
        }
    }
    keys
}

/// Values of `key = "..."` in a TOML file, only where `key` is a whole word.
fn toml_values(text: &str, key: &str) -> Vec<String> {
    let needle = format!("{key} = \"");
    let mut out = Vec::new();
    for (idx, _) in text.match_indices(&needle) {
        let before = text[..idx].chars().next_back();
        if before.is_some_and(|c| c.is_ascii_alphanumeric() || c == '_') {
            continue;
        }
        let start = idx + needle.len();
        if let Some(len) = text[start..].find('"') {
            out.push(text[start..start + len].to_string());
        }
    }
    out
}

/// Catalog key shape: lowercase segments separated by dots, at least one dot.
fn is_catalog_key(value: &str) -> bool {
    let segments: Vec<&str> = value.split('.').collect();
    segments.len() >= 2
        && segments
            .iter()
            .all(|s| !s.is_empty() && s.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_'))
}

/// Every `.rs` file below `dir`, recursively.
fn rust_files(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(dir) else { return };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            rust_files(&path, out);
        } else if path.extension().is_some_and(|e| e == "rs") {
            out.push(path);
        }
    }
}

/// Literal keys of `tr!("...")` calls in a Rust source file (comment lines skipped).
fn tr_literal_keys(text: &str) -> Vec<String> {
    let code: String = text.lines().filter(|l| !l.trim_start().starts_with("//")).collect::<Vec<_>>().join("\n");
    let mut out = Vec::new();
    for (idx, _) in code.match_indices("tr!(") {
        let before = code[..idx].chars().next_back();
        if before.is_some_and(|c| c.is_ascii_alphanumeric() || c == '_') {
            continue;
        }
        let rest = code[idx + "tr!(".len()..].trim_start();
        if let Some(body) = rest.strip_prefix('"')
            && let Some(len) = body.find('"')
        {
            out.push(body[..len].to_string());
        }
    }
    out
}

#[test]
fn it_and_en_catalogs_define_the_same_keys() {
    let root = repo_root();
    let mut problems = Vec::new();
    let dirs = catalog_dirs(&root);
    assert!(!dirs.is_empty(), "nessun catalogo locales/ trovato");
    for dir in &dirs {
        let it = catalog_keys(&dir.join("locales/it.yml"));
        let en = catalog_keys(&dir.join("locales/en.yml"));
        assert!(!it.is_empty(), "{}: catalogo it vuoto o non leggibile", dir.display());
        for k in it.difference(&en) {
            problems.push(format!("{}: key `{k}` only in it.yml", dir.display()));
        }
        for k in en.difference(&it) {
            problems.push(format!("{}: key `{k}` only in en.yml", dir.display()));
        }
    }
    assert!(problems.is_empty(), "catalog mismatch:\n{}", problems.join("\n"));
}

#[test]
fn api_toml_message_keys_exist_in_catalogs() {
    let root = repo_root();
    let mut problems = Vec::new();
    for dir in catalog_dirs(&root) {
        let Ok(api) = fs::read_to_string(dir.join("api.toml")) else { continue };
        let it = catalog_keys(&dir.join("locales/it.yml"));
        let en = catalog_keys(&dir.join("locales/en.yml"));
        for key in ["message", "not_found"] {
            for value in toml_values(&api, key).into_iter().filter(|v| is_catalog_key(v)) {
                if !it.contains(&value) {
                    problems.push(format!("{}/api.toml: `{value}` missing in it.yml", dir.display()));
                }
                if !en.contains(&value) {
                    problems.push(format!("{}/api.toml: `{value}` missing in en.yml", dir.display()));
                }
            }
        }
    }
    assert!(problems.is_empty(), "api.toml keys without catalog entry:\n{}", problems.join("\n"));
}

#[test]
fn tr_literal_keys_exist_in_the_crate_catalog() {
    let root = repo_root();
    let mut problems = Vec::new();
    let mut scanned = 0usize;
    for dir in catalog_dirs(&root) {
        let it = catalog_keys(&dir.join("locales/it.yml"));
        let en = catalog_keys(&dir.join("locales/en.yml"));
        let mut files = Vec::new();
        rust_files(&dir.join("src"), &mut files);
        for file in files {
            let text = fs::read_to_string(&file).unwrap_or_else(|e| panic!("{}: {e}", file.display()));
            for key in tr_literal_keys(&text) {
                scanned += 1;
                if !it.contains(&key) {
                    problems.push(format!("{}: `{key}` missing in it.yml", file.display()));
                }
                if !en.contains(&key) {
                    problems.push(format!("{}: `{key}` missing in en.yml", file.display()));
                }
            }
        }
    }
    assert!(scanned > 0, "nessun tr! trovato: lo scanner non funziona");
    assert!(problems.is_empty(), "tr! keys without catalog entry:\n{}", problems.join("\n"));
}
