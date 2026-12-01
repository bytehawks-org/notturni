//! Cloudflare Turnstile token verification.

use serde_json::Value;
use std::time::Duration;

const DEFAULT_VERIFY_URL: &str = "https://challenges.cloudflare.com/turnstile/v0/siteverify";
const VERIFY_TIMEOUT: Duration = Duration::from_secs(10);

/// Fails closed: the purpose is to stop bots, so an unreachable service rejects the request.
/// `url` replaces the Cloudflare endpoint.
pub async fn verify(url: Option<&str>, secret: &str, token: &str, ip: Option<&str>) -> bool {
    let mut form = vec![("secret", secret), ("response", token)];
    if let Some(ip) = ip {
        form.push(("remoteip", ip));
    }
    let Ok(client) = reqwest::Client::builder().timeout(VERIFY_TIMEOUT).build() else { return false };
    let result = async {
        let url = url.unwrap_or(DEFAULT_VERIFY_URL);
        let resp = client.post(url).form(&form).send().await?.error_for_status()?;
        resp.json::<Value>().await
    }
    .await;
    match result {
        Ok(v) => v.get("success").and_then(Value::as_bool).unwrap_or(false),
        Err(e) => {
            tracing::warn!("verifica Turnstile fallita (servizio irraggiungibile o errore): {e}");
            false
        }
    }
}
