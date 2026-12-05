//! Temporary directory with 0700 permissions, removed when it goes out of scope. It holds the working clone, the
//! isolated git HOME and, for SSH, the decrypted private key: it must not outlive the run.

use std::{
    os::unix::fs::{DirBuilderExt, PermissionsExt},
    path::{Path, PathBuf},
};
use uuid::Uuid;

pub struct Scratch(PathBuf);

impl Scratch {
    pub fn create() -> std::io::Result<Scratch> {
        let root = std::env::temp_dir().join(format!("noct-git-sync-{}", Uuid::new_v4()));
        std::fs::DirBuilder::new().mode(0o700).create(&root)?;
        let s = Scratch(root);
        std::fs::create_dir(s.repo())?;
        std::fs::create_dir(s.home())?;
        Ok(s)
    }

    pub fn root(&self) -> &Path {
        &self.0
    }

    pub fn repo(&self) -> PathBuf {
        self.0.join("repo")
    }

    pub fn home(&self) -> PathBuf {
        self.0.join("home")
    }

    /// Writes a file reserved to the owner (0600) and returns its path.
    pub fn write_private(&self, name: &str, content: &str) -> std::io::Result<PathBuf> {
        let path = self.0.join(name);
        std::fs::write(&path, content)?;
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600))?;
        Ok(path)
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}
