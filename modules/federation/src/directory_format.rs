//! Wire format of the signed directory snapshot, shared by the authority (module `directory`) and
//! by the instances that copy it.
//!
//! A snapshot is a JSON text signed as it is (see [`noct_security::snapshot`]): nothing is
//! canonicalised. The text is untrusted until [`SignedSnapshot::verify`] accepts it. Every length and
//! character is checked; unknown fields are ignored, so that fields can be added within a version.
//!
//! The format check does not compare `seq` or `expires_at` with anything: the reader decides what to
//! do with an old or expired snapshot (see [`Snapshot::is_expired`]).

use crate::{
    fqdn,
    peers::{PeerKey, clean_text},
};
use chrono::{DateTime, TimeDelta, Utc};
use noct_security::{fedkey::PublicKey, snapshot};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

/// Format version.
pub const VERSION: u32 = 1;
/// Days between `generated_at` and `expires_at`; a longer validity is refused.
pub const VALIDITY_DAYS: i64 = 7;
/// Largest snapshot text, in bytes.
pub const MAX_BODY_BYTES: usize = 2 * 1024 * 1024;
/// Largest response that carries a snapshot: JSON escaping can at most double the text.
pub const MAX_RESPONSE_BYTES: usize = 2 * MAX_BODY_BYTES + 1024;
pub const MAX_ENTRIES: usize = 2000;
/// Field limits, in characters.
pub const MAX_NAME_CHARS: usize = 120;
pub const MAX_DESCRIPTION_CHARS: usize = 300;
pub const MAX_LANGUAGE_CHARS: usize = 35;
pub const MAX_SOFTWARE_VERSION_CHARS: usize = 64;
/// List limits.
pub const MAX_LANGUAGES: usize = 10;
pub const MAX_PROTOCOL_VERSIONS: usize = 16;
pub const MAX_KEYS: usize = 16;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum EntryKind {
    /// Only platforms are listed in version 1.
    Platform,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum EntryStatus {
    Active,
    /// The authority could not verify the instance for some days.
    Unreachable,
}

/// A listed instance. The data serves discovery only: trust always comes from the reader's own
/// DNS and HTTPS verification.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Entry {
    pub fqdn: String,
    pub kind: EntryKind,
    /// Plain text.
    pub name: String,
    /// Plain text, possibly empty.
    pub description: String,
    pub languages: Vec<String>,
    pub protocol_versions: Vec<u32>,
    pub keys: Vec<PeerKey>,
    /// DNSSEC signal seen by the authority; `None` = unknown.
    pub dnssec: Option<bool>,
    pub software_version: String,
    pub status: EntryStatus,
    pub last_verified_at: DateTime<Utc>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Snapshot {
    pub v: u32,
    /// Name of the instance that signed the snapshot.
    pub authority: String,
    /// Grows with every new snapshot.
    pub seq: i64,
    pub generated_at: DateTime<Utc>,
    pub expires_at: DateTime<Utc>,
    /// The authority that this one took over from, if any.
    pub previous_authority: Option<String>,
    /// Lowercase hex SHA-256 of the text of the previous snapshot, if any.
    pub previous_sha256: Option<String>,
    pub entries: Vec<Entry>,
}

/// The answer of `GET /federation/authority/snapshot`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SignedSnapshot {
    /// The exact signed text.
    pub snapshot: String,
    /// Detached signature of the text, unpadded base64url.
    pub signature: String,
    /// Identifier of the signing key of the authority.
    pub kid: String,
}

/// Why a snapshot is refused. The text names the field, never its content.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum FormatError {
    #[error("snapshot too large")]
    TooLarge,
    #[error("snapshot is not well formed")]
    Malformed,
    #[error("invalid snapshot field `{0}`")]
    Invalid(&'static str),
    #[error("snapshot signed with an unknown key")]
    UnknownKey,
    #[error("snapshot signature not accepted")]
    Signature,
}

fn require(ok: bool, field: &'static str) -> Result<(), FormatError> {
    if ok { Ok(()) } else { Err(FormatError::Invalid(field)) }
}

/// At most `max` characters, without control or invisible characters and surrounding spaces.
fn is_plain(text: &str, max: usize) -> bool {
    text.chars().count() <= max && clean_text(text) == text
}

/// A language tag: ASCII letters, digits and hyphens, starting with a letter.
pub fn is_language(tag: &str) -> bool {
    (2..=MAX_LANGUAGE_CHARS).contains(&tag.len())
        && tag.starts_with(|c: char| c.is_ascii_alphabetic())
        && tag.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
}

/// A peer name in its canonical form.
fn is_name(name: &str, allow_private: bool) -> bool {
    fqdn::normalize(name, allow_private).is_some_and(|n| n == name)
}

impl Entry {
    /// Checks every field. `allow_private` accepts the development names of [`fqdn::normalize`].
    pub fn validate(&self, allow_private: bool) -> Result<(), FormatError> {
        require(is_name(&self.fqdn, allow_private), "fqdn")?;
        require(!self.name.is_empty() && is_plain(&self.name, MAX_NAME_CHARS), "name")?;
        require(is_plain(&self.description, MAX_DESCRIPTION_CHARS), "description")?;
        require(self.languages.len() <= MAX_LANGUAGES && self.languages.iter().all(|l| is_language(l)), "languages")?;
        require(
            !self.protocol_versions.is_empty() && self.protocol_versions.len() <= MAX_PROTOCOL_VERSIONS,
            "protocol_versions",
        )?;
        require(!self.keys.is_empty() && self.keys.len() <= MAX_KEYS, "keys")?;
        let mut kids = HashSet::new();
        for key in &self.keys {
            let matches = PublicKey::from_base64url(&key.r#pub).is_ok_and(|p| p.kid() == key.kid);
            require(matches && kids.insert(&key.kid), "keys")?;
        }
        require(is_plain(&self.software_version, MAX_SOFTWARE_VERSION_CHARS), "software_version")
    }
}

impl Snapshot {
    /// Parses and validates a snapshot text. The signature is not checked here.
    pub fn parse(text: &str, allow_private: bool) -> Result<Self, FormatError> {
        if text.len() > MAX_BODY_BYTES {
            return Err(FormatError::TooLarge);
        }
        let snapshot: Self = serde_json::from_str(text).map_err(|_| FormatError::Malformed)?;
        snapshot.validate(allow_private)?;
        Ok(snapshot)
    }

    pub fn validate(&self, allow_private: bool) -> Result<(), FormatError> {
        require(self.v == VERSION, "v")?;
        require(is_name(&self.authority, allow_private), "authority")?;
        require(self.seq >= 1, "seq")?;
        let validity = self.expires_at.signed_duration_since(self.generated_at);
        require(validity > TimeDelta::zero() && validity <= TimeDelta::days(VALIDITY_DAYS), "expires_at")?;
        require(self.previous_authority.as_ref().is_none_or(|a| is_name(a, allow_private)), "previous_authority")?;
        let hex = |h: &String| h.len() == 64 && h.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'));
        require(self.previous_sha256.as_ref().is_none_or(hex), "previous_sha256")?;
        require(self.entries.len() <= MAX_ENTRIES, "entries")?;
        let mut names = HashSet::new();
        for entry in &self.entries {
            entry.validate(allow_private)?;
            require(names.insert(&entry.fqdn), "entries")?;
        }
        Ok(())
    }

    pub fn is_expired(&self, now: DateTime<Utc>) -> bool {
        self.expires_at <= now
    }
}

impl SignedSnapshot {
    /// The snapshot, only if one of `keys` (the verified keys of the authority) signed the exact text
    /// and the text is valid. The caller must still compare `authority`, `seq` and the expiry.
    pub fn verify(&self, keys: &[PeerKey], allow_private: bool) -> Result<Snapshot, FormatError> {
        if self.snapshot.len() > MAX_BODY_BYTES {
            return Err(FormatError::TooLarge);
        }
        let now = Utc::now();
        let key = keys
            .iter()
            .find(|k| k.kid == self.kid && k.not_after.is_none_or(|t| t > now))
            .ok_or(FormatError::UnknownKey)?;
        let key = PublicKey::from_base64url(&key.r#pub).map_err(|_| FormatError::UnknownKey)?;
        snapshot::verify(&key, self.snapshot.as_bytes(), &self.signature).map_err(|_| FormatError::Signature)?;
        Snapshot::parse(&self.snapshot, allow_private)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use noct_security::fedkey::InstanceKey;
    use serde_json::{Value, json};

    fn key(seed: u8) -> PeerKey {
        let public = InstanceKey::from_seed(&[seed; 32]).public_key();
        PeerKey { kid: public.kid(), r#pub: public.to_base64url(), not_after: None }
    }

    fn entry(fqdn: &str) -> Value {
        json!({ "fqdn": fqdn, "kind": "platform", "name": "Peer", "description": "", "languages": ["it", "en-GB"],
            "protocol_versions": [1], "keys": [key(2)], "dnssec": null, "software_version": "0.0.1",
            "status": "active", "last_verified_at": "2026-01-01T00:00:00Z" })
    }

    fn document() -> Value {
        json!({ "v": 1, "authority": "directory.example.com", "seq": 1, "generated_at": "2026-01-01T00:00:00Z",
            "expires_at": "2026-01-08T00:00:00Z", "previous_authority": null, "previous_sha256": null,
            "entries": [entry("peer.example.com")] })
    }

    fn parse(doc: &Value) -> Result<Snapshot, FormatError> {
        Snapshot::parse(&doc.to_string(), false)
    }

    #[test]
    fn a_valid_snapshot_is_accepted_and_expires() {
        let mut doc = document();
        doc["added_later"] = json!(true);
        let snapshot = parse(&doc).unwrap();
        assert!(!snapshot.is_expired("2026-01-07T23:59:59Z".parse().unwrap()));
        assert!(snapshot.is_expired("2026-01-08T00:00:00Z".parse().unwrap()));
    }

    #[test]
    fn header_fields_are_checked() {
        for (field, value) in [
            ("v", json!(2)),
            ("authority", json!("Directory.Example.com")),
            ("authority", json!("127.0.0.1")),
            ("seq", json!(0)),
            ("expires_at", json!("2026-01-08T00:00:01Z")),
            ("expires_at", json!("2026-01-01T00:00:00Z")),
            ("previous_authority", json!("a b")),
            ("previous_sha256", json!("A".repeat(64))),
            ("previous_sha256", json!("ab")),
            ("entries", json!([entry("peer.example.com"), entry("peer.example.com")])),
        ] {
            let mut doc = document();
            doc[field] = value;
            assert_eq!(parse(&doc), Err(FormatError::Invalid(field)), "{field}");
        }
    }

    #[test]
    fn entry_fields_and_caps_are_checked() {
        let wrong_kid = json!([{ "kid": key(3).kid, "pub": key(2).r#pub, "not_after": null }]);
        for (field, value) in [
            ("fqdn", json!("localhost")),
            ("name", json!("")),
            ("name", json!("a".repeat(121))),
            ("name", json!("a\u{202e}b")),
            ("description", json!("a".repeat(301))),
            ("description", json!("a\nb")),
            ("languages", json!(vec!["it"; 11])),
            ("languages", json!(["<b>"])),
            ("protocol_versions", json!([])),
            ("protocol_versions", json!(vec![1; 17])),
            ("keys", json!([])),
            ("keys", json!(vec![key(2); 17])),
            ("keys", json!([key(2), key(2)])),
            ("keys", wrong_kid),
            ("software_version", json!("a".repeat(65))),
        ] {
            let mut doc = document();
            doc["entries"][0][field] = value;
            assert_eq!(parse(&doc), Err(FormatError::Invalid(field)), "{field}");
        }
        for (field, value) in [("kind", json!("solo")), ("status", json!("delisted"))] {
            let mut doc = document();
            doc["entries"][0][field] = value;
            assert_eq!(parse(&doc), Err(FormatError::Malformed), "{field}");
        }
        let mut doc = document();
        doc["entries"][0]["name"] = json!("é".repeat(120));
        assert!(parse(&doc).is_ok());
    }

    #[test]
    fn size_and_entry_count_are_capped() {
        let mut doc = document();
        doc["entries"] = (0..=MAX_ENTRIES).map(|i| entry(&format!("p{i}.example.com"))).collect();
        assert_eq!(parse(&doc), Err(FormatError::Invalid("entries")));
        let huge = " ".repeat(MAX_BODY_BYTES + 1);
        assert_eq!(Snapshot::parse(&huge, false), Err(FormatError::TooLarge));
    }

    #[test]
    fn only_the_exact_text_signed_by_a_known_key_verifies() {
        let signer = InstanceKey::from_seed(&[1; 32]);
        let text = document().to_string();
        let signed = SignedSnapshot {
            signature: snapshot::sign(&signer, text.as_bytes()),
            kid: signer.public_key().kid(),
            snapshot: text,
        };
        assert_eq!(signed.verify(&[key(1)], false).unwrap().seq, 1);
        assert_eq!(signed.verify(&[key(2)], false), Err(FormatError::UnknownKey));
        let mut expired = key(1);
        expired.not_after = Some(Utc::now() - TimeDelta::seconds(1));
        assert_eq!(signed.verify(&[expired], false), Err(FormatError::UnknownKey));
        let mut changed = signed.clone();
        changed.snapshot.push(' ');
        assert_eq!(changed.verify(&[key(1)], false), Err(FormatError::Signature));
    }
}
