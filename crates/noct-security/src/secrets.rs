//! Cifratura a riposo dei segreti che il server deve poter rileggere (es. il segreto TOTP, che serve
//! in chiaro per verificare un codice e quindi non si può salvare come hash).
//!
//! ChaCha20-Poly1305 con nonce casuale per ogni valore; il valore salvato è `enc:v1:<base64url(nonce||cifrato)>`.
//! Un valore senza prefisso è considerato in chiaro (righe scritte prima dell'introduzione della
//! cifratura): si legge ancora e viene riscritto cifrato alla prima occasione.
//!
//! La chiave è dedicata (`NOCT_SECRETS_KEY`) o, in sua assenza, derivata dal segreto JWT con una
//! separazione di dominio: ruotare il segreto JWT senza una chiave dedicata rende illeggibili i valori
//! cifrati, per questo in produzione la chiave dedicata è raccomandata. Impostare la chiave dedicata in
//! un secondo momento non rompe i valori precedenti: [`open_any`] li legge con la chiave
//! derivata, a patto che il segreto JWT non sia cambiato.
//!
//! Con un sale facoltativo (`NOCT_SECRETS_SALT`) la chiave dedicata si deriva con [`derive_salted_key`];
//! cambiare o togliere il sale rende illeggibili i valori cifrati con esso.
//!
//! Il formato `enc:v2:` ([`seal_bound`], [`open_bound`]) autentica anche dei dati associati, di norma la
//! destinazione per cui il segreto è stato salvato ([`binding`]): se questi cambiano il valore non si apre.

use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use chacha20poly1305::{
    ChaCha20Poly1305, Key, Nonce,
    aead::{Aead, KeyInit as AeadKeyInit, Payload},
};
use hmac::{Hmac, KeyInit, Mac};
use serde_json::{Map, Value};
use sha2::Sha256;

const PREFIX: &str = "enc:v1:";
const BOUND_PREFIX: &str = "enc:v2:";
const NONCE_LEN: usize = 12;

#[derive(Debug, thiserror::Error)]
pub enum SecretError {
    #[error("valore cifrato non valido")]
    Malformed,
    #[error("decifratura non riuscita: chiave diversa da quella usata per cifrare")]
    Decrypt,
}

/// Chiave di 32 byte. Da una chiave dedicata se presente, altrimenti derivata dal segreto JWT.
pub fn derive_key(dedicated: Option<&str>, jwt_secret: &str) -> [u8; 32] {
    let (ikm, info): (&[u8], &[u8]) = match dedicated {
        Some(k) if !k.is_empty() => (k.as_bytes(), b"noct:secrets:v1:dedicated"),
        _ => (jwt_secret.as_bytes(), b"noct:secrets:v1:from-jwt"),
    };
    hmac_sha256(ikm, &[info])
}

/// Chiave dalla chiave dedicata e dal sale: HKDF-SHA256 (RFC 5869) con un solo blocco di uscita.
pub fn derive_salted_key(dedicated: &str, salt: &str) -> [u8; 32] {
    let prk = hmac_sha256(salt.as_bytes(), &[dedicated.as_bytes()]);
    hmac_sha256(&prk, &[b"noct:secrets:v1:dedicated-salted", &[1]])
}

fn hmac_sha256(key: &[u8], parts: &[&[u8]]) -> [u8; 32] {
    let mut mac = Hmac::<Sha256>::new_from_slice(key).expect("HMAC accetta chiavi di qualsiasi lunghezza");
    for part in parts {
        mac.update(part);
    }
    mac.finalize().into_bytes().into()
}

/// `true` per un valore cifrato, in uno dei due formati.
pub fn is_sealed(stored: &str) -> bool {
    stored.starts_with(PREFIX) || stored.starts_with(BOUND_PREFIX)
}

/// Cifra `plaintext`; il risultato è diverso a ogni chiamata (nonce casuale).
pub fn seal(key: &[u8; 32], plaintext: &str) -> String {
    format!("{PREFIX}{}", encrypt(key, &[], plaintext))
}

/// Come [`seal`], legando il valore ad `aad`: si apre solo con gli stessi dati associati.
pub fn seal_bound(key: &[u8; 32], aad: &[u8], plaintext: &str) -> String {
    format!("{BOUND_PREFIX}{}", encrypt(key, aad, plaintext))
}

/// Apre un valore di [`seal_bound`] con la prima chiave di `keys` che lo decifra. Il testo in chiaro e il
/// formato non legato sono rifiutati: non esiste un ripiego.
pub fn open_bound(keys: &[[u8; 32]], aad: &[u8], stored: &str) -> Result<String, SecretError> {
    let encoded = stored.strip_prefix(BOUND_PREFIX).ok_or(SecretError::Malformed)?;
    for key in keys {
        match decrypt(key, aad, encoded) {
            Err(SecretError::Decrypt) => {}
            other => return other,
        }
    }
    Err(SecretError::Decrypt)
}

/// I dati associati di [`seal_bound`]: un array JSON con il contesto d'uso, gli identificativi e i campi
/// non sensibili in ordine di nome. I campi `null` si omettono, così un campo aggiunto in futuro e assente
/// nei valori già salvati non li invalida.
pub fn binding(context: &str, ids: &[&str], fields: &Map<String, Value>) -> Vec<u8> {
    let mut fields: Vec<(&String, &Value)> = fields.iter().filter(|(_, v)| !v.is_null()).collect();
    fields.sort_by_key(|(name, _)| *name);
    // coppie e non un oggetto: l'ordine non dipende dalle funzionalità di `serde_json`
    serde_json::to_vec(&(context, ids, fields)).expect("serializzazione in memoria di valori JSON")
}

fn encrypt(key: &[u8; 32], aad: &[u8], plaintext: &str) -> String {
    let mut nonce = [0u8; NONCE_LEN];
    getrandom::fill(&mut nonce).expect("generatore casuale del sistema operativo non disponibile");
    let cipher = ChaCha20Poly1305::new(Key::from_slice(key));
    let payload = Payload { msg: plaintext.as_bytes(), aad };
    let sealed = cipher.encrypt(Nonce::from_slice(&nonce), payload).expect("cifratura in memoria");
    let mut blob = nonce.to_vec();
    blob.extend(sealed);
    URL_SAFE_NO_PAD.encode(blob)
}

/// Il valore in chiaro. Un valore senza prefisso (scritto prima della cifratura) si restituisce com'è;
/// uno legato ([`seal_bound`]) è rifiutato.
pub fn open(key: &[u8; 32], stored: &str) -> Result<String, SecretError> {
    if stored.starts_with(BOUND_PREFIX) {
        return Err(SecretError::Malformed);
    }
    let Some(encoded) = stored.strip_prefix(PREFIX) else { return Ok(stored.to_string()) };
    decrypt(key, &[], encoded)
}

fn decrypt(key: &[u8; 32], aad: &[u8], encoded: &str) -> Result<String, SecretError> {
    let blob = URL_SAFE_NO_PAD.decode(encoded).map_err(|_| SecretError::Malformed)?;
    if blob.len() <= NONCE_LEN {
        return Err(SecretError::Malformed);
    }
    let (nonce, cipher_text) = blob.split_at(NONCE_LEN);
    let plain = ChaCha20Poly1305::new(Key::from_slice(key))
        .decrypt(Nonce::from_slice(nonce), Payload { msg: cipher_text, aad })
        .map_err(|_| SecretError::Decrypt)?;
    String::from_utf8(plain).map_err(|_| SecretError::Malformed)
}

/// Come [`open`], provando le chiavi in ordine: serve per i valori cifrati prima che fossero impostati la
/// chiave dedicata o il sale. I nuovi valori si cifrano sempre con la prima.
pub fn open_any(keys: &[[u8; 32]], stored: &str) -> Result<String, SecretError> {
    for key in keys {
        match open(key, stored) {
            Err(SecretError::Decrypt) => {}
            other => return other,
        }
    }
    Err(SecretError::Decrypt)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sealed_values_round_trip_and_differ_each_time() {
        let key = derive_key(None, "un-segreto-jwt-di-prova-abbastanza-lungo");
        let a = seal(&key, "JBSWY3DPEHPK3PXP");
        let b = seal(&key, "JBSWY3DPEHPK3PXP");
        assert_ne!(a, b, "nonce diverso a ogni cifratura");
        assert!(is_sealed(&a) && !a.contains("JBSWY3DP"));
        assert_eq!(open(&key, &a).unwrap(), "JBSWY3DPEHPK3PXP");
        assert_eq!(open(&key, &b).unwrap(), "JBSWY3DPEHPK3PXP");
    }

    #[test]
    fn plaintext_values_from_before_the_encryption_still_open() {
        let key = derive_key(None, "x");
        assert_eq!(open(&key, "JBSWY3DPEHPK3PXP").unwrap(), "JBSWY3DPEHPK3PXP");
        assert!(!is_sealed("JBSWY3DPEHPK3PXP"));
    }

    #[test]
    fn a_wrong_key_or_a_tampered_value_is_rejected() {
        let key = derive_key(Some("chiave-dedicata"), "jwt");
        let other = derive_key(Some("altra-chiave"), "jwt");
        let sealed = seal(&key, "segreto");
        assert!(matches!(open(&other, &sealed), Err(SecretError::Decrypt)));
        let mut tampered = sealed.clone();
        tampered.pop();
        tampered.push('A');
        assert!(open(&key, &tampered).is_err());
        assert!(matches!(open(&key, "enc:v1:@@@"), Err(SecretError::Malformed)));
        assert!(matches!(open(&key, "enc:v1:AAAA"), Err(SecretError::Malformed)));
    }

    #[test]
    fn the_fallback_key_opens_older_values_only_when_it_matches() {
        let primary = derive_key(Some("chiave-dedicata"), "jwt");
        let fallback = derive_key(None, "jwt");
        for key in [&primary, &fallback] {
            assert_eq!(open_any(&[primary, fallback], &seal(key, "segreto")).unwrap(), "segreto");
        }
        // segreto JWT cambiato o chiave estranea: nessuna delle due decifra
        for foreign in [derive_key(None, "jwt-nuovo"), derive_key(Some("altra-chiave"), "jwt")] {
            let sealed = seal(&foreign, "segreto");
            assert!(matches!(open_any(&[primary, fallback], &sealed), Err(SecretError::Decrypt)));
        }
        assert_eq!(open_any(&[primary, fallback], "in-chiaro").unwrap(), "in-chiaro");
        assert!(matches!(open_any(&[primary, fallback], "enc:v1:AAAA"), Err(SecretError::Malformed)));
    }

    fn fields(value: serde_json::Value) -> Map<String, Value> {
        value.as_object().unwrap().clone()
    }

    #[test]
    fn a_bound_value_opens_only_with_the_same_associated_data() {
        let key = derive_key(Some("chiave-dedicata"), "jwt");
        let saved = fields(serde_json::json!({"host": "a.example.com", "port": 465, "user": null}));
        let aad = binding("test", &["one"], &saved);
        let sealed = seal_bound(&key, &aad, "segreto");
        assert!(sealed.starts_with("enc:v2:") && is_sealed(&sealed) && !sealed.contains("segreto"));
        assert_eq!(open_bound(&[key], &aad, &sealed).unwrap(), "segreto");
        for other in [
            binding("test", &["one"], &fields(serde_json::json!({"host": "b.example.com", "port": 465}))),
            binding("test", &["one"], &fields(serde_json::json!({"host": "a.example.com", "port": "465"}))),
            binding("test", &["one"], &fields(serde_json::json!({"host": "a.example.com"}))),
            binding("test", &["two"], &saved),
            binding("other", &["one"], &saved),
            Vec::new(),
        ] {
            assert!(matches!(open_bound(&[key], &other, &sealed), Err(SecretError::Decrypt)));
        }
        // niente ripieghi: né in chiaro né nel formato non legato, e il prefisso non si può riscrivere
        for unbound in ["segreto".to_string(), seal(&key, "segreto")] {
            assert!(matches!(open_bound(&[key], &aad, &unbound), Err(SecretError::Malformed)));
        }
        assert!(matches!(open(&key, &sealed), Err(SecretError::Malformed)));
        let relabelled = sealed.replace("enc:v2:", "enc:v1:");
        assert!(matches!(open(&key, &relabelled), Err(SecretError::Decrypt)));
        assert!(matches!(open_bound(&[], &aad, &sealed), Err(SecretError::Decrypt)));
    }

    #[test]
    fn the_binding_ignores_order_and_null_fields() {
        let mut reversed = Map::new();
        reversed.insert("b".into(), 2.into());
        reversed.insert("a".into(), 1.into());
        reversed.insert("future".into(), Value::Null);
        assert_eq!(binding("c", &[], &reversed), binding("c", &[], &fields(serde_json::json!({"a": 1, "b": 2}))));
    }

    #[test]
    fn the_salt_changes_the_key() {
        let salted = derive_salted_key("chiave-dedicata", "sale-di-prova-0123");
        assert_eq!(salted, derive_salted_key("chiave-dedicata", "sale-di-prova-0123"));
        assert_ne!(salted, derive_salted_key("chiave-dedicata", "altro-sale-0123456"));
        assert_ne!(salted, derive_salted_key("altra-chiave", "sale-di-prova-0123"));
        assert_ne!(salted, derive_key(Some("chiave-dedicata"), "jwt"));
    }

    #[test]
    fn dedicated_and_derived_keys_are_distinct_and_stable() {
        assert_eq!(derive_key(None, "jwt"), derive_key(None, "jwt"));
        assert_ne!(derive_key(None, "jwt"), derive_key(None, "jwt2"));
        assert_ne!(derive_key(Some("k"), "jwt"), derive_key(None, "jwt"));
        assert_eq!(derive_key(Some(""), "jwt"), derive_key(None, "jwt"));
    }
}
