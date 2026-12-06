//! OpenSSH tools for the SSH mode: deploy key generation, detection and fingerprints of the
//! host key. Everything goes through external binaries (`ssh-keygen`, `ssh-keyscan`) in a cleaned environment.

use crate::scratch::Scratch;
use std::{process::Stdio, time::Duration};
use tokio::process::Command;

const TOOL_TIMEOUT: Duration = Duration::from_secs(25);

pub struct KeyPair {
    pub private: String,
    pub public: String,
}

async fn run_tool(bin: &str, args: &[&str]) -> Result<String, String> {
    let mut cmd = Command::new(bin);
    cmd.args(args).env_clear().stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped()).kill_on_drop(true);
    if let Some(path) = std::env::var_os("PATH") {
        cmd.env("PATH", path);
    }
    let out = tokio::time::timeout(TOOL_TIMEOUT, cmd.output())
        .await
        .map_err(|_| noct_core::tr!("git_sync.tool_timeout", tool = bin))?
        .map_err(|e| noct_core::tr!("git_sync.tool_spawn_failed", tool = bin, error = e))?;
    if !out.status.success() {
        return Err(noct_core::tr!(
            "git_sync.tool_failed",
            tool = bin,
            stderr = String::from_utf8_lossy(&out.stderr).trim()
        ));
    }
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}

/// New ed25519 pair without passphrase (the private key is encrypted at rest afterwards). `comment` ends up in the
/// public key and helps to recognize it in the provider panel.
pub async fn generate_keypair(comment: &str) -> Result<KeyPair, String> {
    let scratch = Scratch::create().map_err(|e| noct_core::tr!("git_sync.scratch_dir_failed", error = e))?;
    let key = scratch.root().join("key");
    let key_str = key.to_string_lossy().into_owned();
    run_tool("ssh-keygen", &["-q", "-t", "ed25519", "-N", "", "-C", comment, "-f", &key_str]).await?;
    let private = std::fs::read_to_string(&key).map_err(|e| noct_core::tr!("git_sync.key_unreadable", error = e))?;
    let public = std::fs::read_to_string(format!("{key_str}.pub"))
        .map_err(|e| noct_core::tr!("git_sync.key_unreadable", error = e))?;
    Ok(KeyPair { private, public: public.trim().to_string() })
}

/// The valid `known_hosts` lines in a text: three fields, recognized key type, no comments.
pub fn parse_known_hosts(text: &str) -> Vec<String> {
    text.lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .filter(|l| {
            let f: Vec<&str> = l.split_whitespace().collect();
            f.len() >= 3 && (f[1].starts_with("ssh-") || f[1].starts_with("ecdsa-")) && !f[0].starts_with('|')
        })
        .map(str::to_string)
        .collect()
}

/// Public host keys, as presented at this moment (to be pinned in the configuration).
pub async fn scan_host(keyscan_bin: &str, host: &str, port: u16) -> Result<String, String> {
    let port_s = port.to_string();
    let out = run_tool(keyscan_bin, &["-T", "10", "-t", "ed25519,ecdsa,rsa", "-p", &port_s, "--", host]).await?;
    let lines = parse_known_hosts(&out);
    if lines.is_empty() {
        return Err(noct_core::tr!("git_sync.host_keys_none", host = host, port = port));
    }
    Ok(lines.join("\n") + "\n")
}

/// `SHA256:...` fingerprints of the keys of a `known_hosts` text, **one per line** and in the same order
/// (`ssh-keygen -l` prints one per valid line; the count must match).
pub async fn fingerprints(known_hosts: &str) -> Result<Vec<String>, String> {
    let scratch = Scratch::create().map_err(|e| noct_core::tr!("git_sync.scratch_dir_failed", error = e))?;
    let file =
        scratch.write_private("keys", known_hosts).map_err(|e| noct_core::tr!("git_sync.write_failed", error = e))?;
    let out = run_tool("ssh-keygen", &["-l", "-E", "sha256", "-f", &file.to_string_lossy()]).await?;
    Ok(out
        .lines()
        .filter_map(|l| l.split_whitespace().nth(1))
        .filter(|f| f.starts_with("SHA256:"))
        .map(str::to_string)
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_wellformed_host_keys_are_kept() {
        let text = "# github.com:22 SSH-2.0-x\ngithub.com ssh-ed25519 AAAAC3Nza\n\n[h]:2222 ecdsa-sha2-nistp256 AAAA\n|1|hashed ssh-rsa AAAA\nbad line\nhost ssh-dss\n";
        assert_eq!(parse_known_hosts(text), ["github.com ssh-ed25519 AAAAC3Nza", "[h]:2222 ecdsa-sha2-nistp256 AAAA"]);
    }

    #[tokio::test]
    async fn generated_keys_are_ed25519_with_a_stable_fingerprint() {
        let pair = generate_keypair("notturni-test").await.unwrap();
        assert!(pair.private.starts_with("-----BEGIN OPENSSH PRIVATE KEY-----"));
        assert!(pair.public.starts_with("ssh-ed25519 ") && pair.public.ends_with(" notturni-test"));
        let fp = fingerprints(&format!("example.com {}", pair.public.rsplit_once(' ').unwrap().0)).await.unwrap();
        assert_eq!(fp.len(), 1);
        assert!(fp[0].starts_with("SHA256:"));
        let other = generate_keypair("x").await.unwrap();
        assert_ne!(pair.private, other.private, "ogni chiave è nuova");
    }
}
