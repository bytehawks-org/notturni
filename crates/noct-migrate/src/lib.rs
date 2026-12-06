//! Declarative migration engine: compares the desired schema (db.toml)
//! with the latest snapshot (schema.lock.json), produces versioned SQL and
//! applies it in order, verifying the checksums.
//!
//! Policy: only additive changes are generated automatically. Everything
//! that can lose data or fail on existing data is *blocked* with an
//! explanation and requires a hand-written SQL migration.

mod diff;
mod files;
mod render;

#[cfg(feature = "apply")]
mod apply;

pub use diff::{Plan, Step, diff};
pub use files::{checksum, parse_file_name, render_file};
pub use render::{create_table_sql, quote};

#[cfg(feature = "apply")]
pub use apply::{
    AppliedMigration, Migration, MigrationError, ModuleMigrations, Status, StatusRow, apply, status, verify_live,
};
