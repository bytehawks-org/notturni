//! Kubernetes reconciler of the Space domains (worker job `tls`, opt-in with
//! `NOCT_CUSTOM_DOMAINS_K8S_ENABLED`). One Ingress per active domain, labelled as owned by this
//! module, routes the domain to the frontend Service. Its `cert-manager.io/cluster-issuer`
//! annotation makes cert-manager issue the TLS certificate (HTTP-01) into `{name}-tls`. Ingress
//! resources of domains that are no longer active are deleted; their certificate Secret stays until
//! cert-manager or an operator removes it.
//!
//! It calls the Kubernetes REST API from inside the pod (service account token and CA), with the
//! permissions of `k8s/worker-rbac.yaml`: list, create, update and delete of `ingresses` in one
//! namespace.

use noct_core::AppState;
use noct_manifest::ConfigValue;
use serde_json::{Value, json};
use std::{collections::HashMap, time::Duration};

const SA_DIR: &str = "/var/run/secrets/kubernetes.io/serviceaccount";
pub const MANAGED_BY: &str = "notturni-custom-domains";
pub const DOMAIN_ANNOTATION: &str = "notturni.eu/domain";
pub const HASH_ANNOTATION: &str = "notturni.eu/spec-hash";
const TIMEOUT: Duration = Duration::from_secs(10);

/// Settings of the reconciler (`k8s_*` in module.toml).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Settings {
    pub enabled: bool,
    pub namespace: String,
    pub cluster_issuer: String,
    pub ingress_class: String,
    pub service: String,
    pub service_port: i64,
    pub api_service: String,
    pub api_service_port: i64,
    pub middlewares: String,
}

impl Settings {
    pub fn from_state(st: &AppState) -> Settings {
        let cfg = st.module_config.get("custom_domains");
        let s = |key: &str, default: &str| match cfg.and_then(|c| c.get(key)) {
            Some(ConfigValue::String(v)) => v.trim().to_string(),
            _ => default.to_string(),
        };
        Settings {
            enabled: matches!(cfg.and_then(|c| c.get("k8s_enabled")), Some(ConfigValue::Bool(true))),
            namespace: s("k8s_namespace", ""),
            cluster_issuer: s("k8s_cluster_issuer", "letsencrypt-prod"),
            ingress_class: s("k8s_ingress_class", "traefik"),
            service: s("k8s_service", "frontend"),
            service_port: match cfg.and_then(|c| c.get("k8s_service_port")) {
                Some(ConfigValue::Int(p)) => *p,
                _ => 3000,
            },
            api_service: s("k8s_api_service", "backend"),
            api_service_port: match cfg.and_then(|c| c.get("k8s_api_service_port")) {
                Some(ConfigValue::Int(p)) => *p,
                _ => 8000,
            },
            middlewares: s("k8s_middlewares", ""),
        }
    }
}

/// Name of the Ingress of a domain: stable, short and valid in any case (FNV-1a of the domain).
pub fn ingress_name(domain: &str) -> String {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in domain.as_bytes() {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x0100_0000_01b3);
    }
    format!("noct-domain-{hash:016x}")
}

/// Desired Ingress of `domain`, without the spec hash annotation.
fn manifest(settings: &Settings, namespace: &str, domain: &str, slug: &str) -> Value {
    let name = ingress_name(domain);
    let mut annotations = json!({
        "cert-manager.io/cluster-issuer": settings.cluster_issuer,
        DOMAIN_ANNOTATION: domain,
        "notturni.eu/space": slug,
    });
    if !settings.middlewares.is_empty() {
        annotations["traefik.ingress.kubernetes.io/router.middlewares"] = json!(settings.middlewares);
    }
    json!({
        "apiVersion": "networking.k8s.io/v1",
        "kind": "Ingress",
        "metadata": {
            "name": name,
            "namespace": namespace,
            "labels": {"app.kubernetes.io/managed-by": MANAGED_BY, "app.kubernetes.io/part-of": "notturni"},
            "annotations": annotations,
        },
        "spec": {
            "ingressClassName": settings.ingress_class,
            "tls": [{"hosts": [domain], "secretName": format!("{name}-tls")}],
            "rules": [{
                "host": domain,
                // `/api` reaches the backend on the domain itself (sign-in on the domain keeps its
                // session cookies on the same origin); the monitor ingest stays with the frontend
                "http": {"paths": [
                    {
                        "path": "/api/v1/monitor",
                        "pathType": "Prefix",
                        "backend": {"service": {"name": settings.service, "port": {"number": settings.service_port}}},
                    },
                    {
                        "path": "/api",
                        "pathType": "Prefix",
                        "backend": {"service": {"name": settings.api_service, "port": {"number": settings.api_service_port}}},
                    },
                    {
                        "path": "/",
                        "pathType": "Prefix",
                        "backend": {"service": {"name": settings.service, "port": {"number": settings.service_port}}},
                    },
                ]},
            }],
        },
    })
}

/// Desired Ingress with the hash of its content in an annotation: a changed setting or slug
/// changes the hash, and the reconciler replaces the resource.
pub fn desired(settings: &Settings, namespace: &str, domain: &str, slug: &str) -> Value {
    let mut ingress = manifest(settings, namespace, domain, slug);
    let hash = ingress_name(&ingress.to_string());
    ingress["metadata"]["annotations"][HASH_ANNOTATION] = json!(hash);
    ingress
}

/// An Ingress owned by the module, as listed by the API.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Existing {
    pub name: String,
    pub hash: String,
    pub resource_version: String,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Action {
    Create(Value),
    Replace { name: String, resource_version: String, ingress: Value },
    Delete(String),
}

/// What to change so that the owned Ingress resources are exactly the desired ones.
pub fn plan(desired: Vec<Value>, existing: &[Existing]) -> Vec<Action> {
    let mut by_name: HashMap<&str, &Existing> = existing.iter().map(|e| (e.name.as_str(), e)).collect();
    let mut actions = Vec::new();
    for ingress in desired {
        let name = ingress["metadata"]["name"].as_str().unwrap_or_default().to_string();
        let hash = ingress["metadata"]["annotations"][HASH_ANNOTATION].as_str().unwrap_or_default();
        match by_name.remove(name.as_str()) {
            None => actions.push(Action::Create(ingress)),
            Some(found) if found.hash != hash => {
                actions.push(Action::Replace { name, resource_version: found.resource_version.clone(), ingress })
            }
            Some(_) => {}
        }
    }
    let mut stale: Vec<&str> = by_name.into_keys().collect();
    stale.sort_unstable();
    actions.extend(stale.into_iter().map(|n| Action::Delete(n.to_string())));
    actions
}

fn existing_from(list: &Value) -> Vec<Existing> {
    list["items"]
        .as_array()
        .map(|items| {
            items
                .iter()
                .filter_map(|item| {
                    let meta = &item["metadata"];
                    Some(Existing {
                        name: meta["name"].as_str()?.to_string(),
                        hash: meta["annotations"][HASH_ANNOTATION].as_str().unwrap_or_default().to_string(),
                        resource_version: meta["resourceVersion"].as_str().unwrap_or_default().to_string(),
                    })
                })
                .collect()
        })
        .unwrap_or_default()
}

/// In-cluster client: API server from the standard `KUBERNETES_SERVICE_*` variables, token and CA of
/// the pod service account.
struct Cluster {
    http: reqwest::Client,
    base: String,
    token: String,
}

impl Cluster {
    fn in_cluster() -> Result<(Cluster, String), String> {
        let host = std::env::var("KUBERNETES_SERVICE_HOST")
            .map_err(|_| "KUBERNETES_SERVICE_HOST assente: il worker non gira in un pod".to_string())?;
        let port = std::env::var("KUBERNETES_SERVICE_PORT").unwrap_or_else(|_| "443".into());
        let read = |file: &str| std::fs::read(format!("{SA_DIR}/{file}")).map_err(|e| format!("{SA_DIR}/{file}: {e}"));
        let token = String::from_utf8_lossy(&read("token")?).trim().to_string();
        let ca = reqwest::Certificate::from_pem(&read("ca.crt")?).map_err(|e| format!("ca.crt: {e}"))?;
        let namespace = String::from_utf8_lossy(&read("namespace").unwrap_or_default()).trim().to_string();
        let http =
            reqwest::Client::builder().timeout(TIMEOUT).add_root_certificate(ca).build().map_err(|e| e.to_string())?;
        let host = if host.contains(':') { format!("[{host}]") } else { host };
        Ok((Cluster { http, base: format!("https://{host}:{port}"), token }, namespace))
    }

    async fn call(&self, method: reqwest::Method, path: &str, body: Option<&Value>) -> Result<Value, String> {
        let mut req = self.http.request(method.clone(), format!("{}{path}", self.base)).bearer_auth(&self.token);
        if let Some(body) = body {
            req = req.json(body);
        }
        let res = req.send().await.map_err(|e| format!("{method} {path}: {e}"))?;
        let status = res.status();
        let value: Value = res.json().await.unwrap_or(Value::Null);
        if status.is_success() || (method == reqwest::Method::DELETE && status.as_u16() == 404) {
            Ok(value)
        } else {
            Err(format!("{method} {path}: {status} {}", value["message"].as_str().unwrap_or_default()))
        }
    }
}

/// Aligns the Ingress resources with the active domains. Returns the number of changes. Does
/// nothing with the reconciler off; a database error stops the run before any deletion.
pub async fn reconcile(st: &AppState) -> Result<usize, String> {
    let settings = Settings::from_state(st);
    if !settings.enabled {
        return Ok(0);
    }
    let domains = crate::blog_domains::active(st).await.map_err(|e| e.to_string())?;
    let (cluster, pod_namespace) = Cluster::in_cluster()?;
    let namespace = if settings.namespace.is_empty() { pod_namespace } else { settings.namespace.clone() };
    if namespace.is_empty() {
        return Err("namespace sconosciuto: imposta NOCT_CUSTOM_DOMAINS_K8S_NAMESPACE".into());
    }
    let collection = format!("/apis/networking.k8s.io/v1/namespaces/{namespace}/ingresses");
    let list = cluster
        .call(
            reqwest::Method::GET,
            &format!("{collection}?labelSelector=app.kubernetes.io%2Fmanaged-by%3D{MANAGED_BY}"),
            None,
        )
        .await?;
    let wanted = domains.iter().map(|(domain, slug)| desired(&settings, &namespace, domain, slug)).collect();
    let actions = plan(wanted, &existing_from(&list));
    let mut errors = Vec::new();
    for action in &actions {
        let result = match action {
            Action::Create(ingress) => cluster.call(reqwest::Method::POST, &collection, Some(ingress)).await,
            Action::Replace { name, resource_version, ingress } => {
                let mut ingress = ingress.clone();
                ingress["metadata"]["resourceVersion"] = json!(resource_version);
                cluster.call(reqwest::Method::PUT, &format!("{collection}/{name}"), Some(&ingress)).await
            }
            Action::Delete(name) => cluster.call(reqwest::Method::DELETE, &format!("{collection}/{name}"), None).await,
        };
        if let Err(e) = result {
            errors.push(e);
        }
    }
    if !actions.is_empty() {
        tracing::info!(changes = actions.len(), errors = errors.len(), "Ingress dei domini degli Spazi allineati");
    }
    if errors.is_empty() { Ok(actions.len()) } else { Err(errors.join("; ")) }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn settings() -> Settings {
        Settings {
            enabled: true,
            namespace: String::new(),
            cluster_issuer: "letsencrypt-prod".into(),
            ingress_class: "traefik".into(),
            service: "frontend".into(),
            service_port: 3000,
            api_service: "backend".into(),
            api_service_port: 8000,
            middlewares: String::new(),
        }
    }

    #[test]
    fn the_ingress_routes_the_domain_to_the_frontend_with_a_certificate() {
        let ing = desired(&settings(), "notturni", "foo.example.com", "foo");
        let name = ingress_name("foo.example.com");
        assert!(name.starts_with("noct-domain-") && name.len() == 28, "{name}");
        assert_eq!(ing["metadata"]["name"], name);
        assert_eq!(ing["metadata"]["labels"]["app.kubernetes.io/managed-by"], MANAGED_BY);
        assert_eq!(ing["metadata"]["annotations"]["cert-manager.io/cluster-issuer"], "letsencrypt-prod");
        assert_eq!(ing["spec"]["tls"][0]["hosts"][0], "foo.example.com");
        assert_eq!(ing["spec"]["tls"][0]["secretName"], format!("{name}-tls"));
        assert_eq!(ing["spec"]["rules"][0]["host"], "foo.example.com");
        let paths = &ing["spec"]["rules"][0]["http"]["paths"];
        assert_eq!(paths[0]["path"], "/api/v1/monitor");
        assert_eq!(paths[0]["backend"]["service"]["name"], "frontend");
        assert_eq!(paths[1]["path"], "/api");
        assert_eq!(paths[1]["backend"]["service"]["name"], "backend");
        assert_eq!(paths[1]["backend"]["service"]["port"]["number"], 8000);
        assert_eq!(paths[2]["path"], "/");
        assert_eq!(paths[2]["backend"]["service"]["port"]["number"], 3000);
        assert!(ing["metadata"]["annotations"].get("traefik.ingress.kubernetes.io/router.middlewares").is_none());
        let with_mw = desired(
            &Settings { middlewares: "notturni-sec@kubernetescrd".into(), ..settings() },
            "notturni",
            "foo.example.com",
            "foo",
        );
        assert_eq!(
            with_mw["metadata"]["annotations"]["traefik.ingress.kubernetes.io/router.middlewares"],
            "notturni-sec@kubernetescrd"
        );
        assert_ne!(
            with_mw["metadata"]["annotations"][HASH_ANNOTATION], ing["metadata"]["annotations"][HASH_ANNOTATION],
            "a changed setting changes the hash"
        );
    }

    #[test]
    fn the_plan_creates_replaces_and_deletes() {
        let s = settings();
        let keep = desired(&s, "ns", "keep.example.com", "keep");
        let changed = desired(&s, "ns", "moved.example.com", "moved");
        let new = desired(&s, "ns", "new.example.com", "new");
        let hash = |v: &Value| v["metadata"]["annotations"][HASH_ANNOTATION].as_str().unwrap().to_string();
        let existing = vec![
            Existing { name: ingress_name("keep.example.com"), hash: hash(&keep), resource_version: "1".into() },
            Existing { name: ingress_name("moved.example.com"), hash: "old".into(), resource_version: "7".into() },
            Existing { name: ingress_name("gone.example.com"), hash: "x".into(), resource_version: "3".into() },
        ];
        let actions = plan(vec![keep, changed.clone(), new.clone()], &existing);
        assert_eq!(
            actions,
            vec![
                Action::Replace {
                    name: ingress_name("moved.example.com"),
                    resource_version: "7".into(),
                    ingress: changed
                },
                Action::Create(new),
                Action::Delete(ingress_name("gone.example.com")),
            ]
        );
        assert!(plan(Vec::new(), &[]).is_empty());
    }

    #[test]
    fn the_listed_ingresses_are_read() {
        let list = json!({"items": [
            {"metadata": {"name": "a", "resourceVersion": "5", "annotations": {HASH_ANNOTATION: "h"}}},
            {"metadata": {"name": "b"}},
            {"metadata": {}},
        ]});
        assert_eq!(
            existing_from(&list),
            vec![
                Existing { name: "a".into(), hash: "h".into(), resource_version: "5".into() },
                Existing { name: "b".into(), hash: String::new(), resource_version: String::new() },
            ]
        );
    }
}
