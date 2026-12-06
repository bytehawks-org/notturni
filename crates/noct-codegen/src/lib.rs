//! Build-time code generator for the modules.
//!
//! From `module.toml`, `api.toml`, `db.toml` (+ `schema.lock.json` and
//! `migrations/*.sql`) it emits into `$OUT_DIR/module_gen.rs`: typed DTOs with
//! validation, handlers and axum router for the CRUD routes, glue to the
//! hand-written `custom` handlers, and the `module()` function with all the
//! embedded sources. The module includes it with:
//!
//! ```ignore
//! include!(concat!(env!("OUT_DIR"), "/module_gen.rs"));
//! ```
//!
//! Manifest errors abort the compilation with one message per line.

mod emit;
mod types;

use noct_manifest::{Manifest, Sources};
use std::{fs, path::Path};

/// To be called from the `build.rs` of the module.
pub fn build() {
    let dir = std::env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR");
    let out = std::env::var("OUT_DIR").expect("OUT_DIR");
    for f in ["module.toml", "api.toml", "db.toml", "schema.lock.json", "migrations"] {
        println!("cargo:rerun-if-changed={f}");
    }
    match generate(Path::new(&dir)) {
        Ok(src) => fs::write(Path::new(&out).join("module_gen.rs"), src).expect("scrittura module_gen.rs"),
        Err(msg) => {
            eprintln!("errore nei manifest del modulo in {dir}:\n{msg}");
            std::process::exit(1);
        }
    }
}

/// Generates the Rust source for the directory of a module.
pub fn generate(dir: &Path) -> Result<String, String> {
    let read = |name: &str| -> Result<Option<String>, String> {
        match fs::read_to_string(dir.join(name)) {
            Ok(s) => Ok(Some(s)),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(format!("{name}: {e}")),
        }
    };
    let module = read("module.toml")?.ok_or("manca module.toml")?;
    let api = read("api.toml")?;
    let db = read("db.toml")?;
    let lock = read("schema.lock.json")?;
    let manifest =
        Manifest::parse(Sources { module: &module, api: api.as_deref(), db: db.as_deref(), lock: lock.as_deref() })
            .map_err(|issues| issues.to_string())?;

    let mut migrations = Vec::new();
    if let Ok(rd) = fs::read_dir(dir.join("migrations")) {
        for entry in rd.flatten() {
            let file = entry.file_name().to_string_lossy().to_string();
            if file == ".gitkeep" {
                continue;
            }
            let (version, name) = noct_migrate::parse_file_name(&file).ok_or_else(|| {
                format!("migrations/{file}: nome non valido (atteso NNNN_nome.sql, es. 0001_init.sql)")
            })?;
            migrations.push((version, name, file));
        }
    }
    migrations.sort();
    for (i, (v, _, file)) in migrations.iter().enumerate() {
        if *v != i as u32 + 1 {
            return Err(format!("migrations/{file}: le versioni devono essere consecutive da 0001"));
        }
    }

    emit::emit(&manifest, api.is_some(), db.is_some(), lock.is_some(), &migrations)
}
