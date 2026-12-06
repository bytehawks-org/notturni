use crate::{Actor, ApiError, AppState, BlogRef, RequestMeta, TokenPrincipal};
use axum::{
    Json,
    body::Bytes,
    extract::RawPathParams,
    http::{HeaderMap, Method, StatusCode, Uri},
    response::{IntoResponse, Response},
};
use noct_manifest::ConfigValue;
use serde::{Serialize, de::DeserializeOwned};
use std::collections::HashMap;
use uuid::Uuid;

/// Access policy of a route (see `auth` in api.toml).
#[derive(Debug, Clone, Copy)]
pub enum Policy {
    Public,
    /// User session (JWT).
    User,
    /// API token (core or user).
    Token,
    /// User session or API token.
    UserOrToken,
    BlogWrite,
    PlatformRole(&'static [&'static str]),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RateKey {
    Ip,
    User,
}

#[derive(Debug, Clone, Copy)]
pub struct RateSpec {
    pub key: RateKey,
    pub max: u32,
    pub window_secs: u64,
}

/// Static metadata of a route, emitted by the codegen.
#[derive(Debug, Clone, Copy)]
pub struct RouteSpec {
    pub module: &'static str,
    pub id: &'static str,
    pub policy: Policy,
    pub rate: Option<RateSpec>,
    /// Reader accounts may use this authenticated route (`reader` in api.toml).
    pub reader: bool,
}

/// Context passed to the `custom` handlers after authentication, authorization
/// and rate limit have been applied.
pub struct RouteCtx {
    pub state: AppState,
    /// User with a valid session (JWT).
    pub actor: Option<Actor>,
    /// Valid API token.
    pub token: Option<TokenPrincipal>,
    /// Present if the route declares `scope = { blog = ... }`.
    pub blog: Option<BlogRef>,
    /// Request method.
    pub method: Method,
    /// Request URI as received, before the `/api/v1/spaces` alias rewrite and before the router
    /// strips the `/api/v1` prefix. Path and query are not percent-decoded: use them to verify
    /// request signatures. Use `path` and `query` to read parameters.
    pub uri: Uri,
    pub path: HashMap<String, String>,
    pub query: HashMap<String, String>,
    pub headers: HeaderMap,
    /// Raw request body: present for the routes with `request` (already
    /// parsed into `body`; here it reads the extension fields) and for
    /// those with `upload`; empty otherwise.
    pub body: Bytes,
    pub meta: RequestMeta,
    pub module: &'static str,
}

impl RouteCtx {
    fn config_value(&self, key: &str) -> Option<&ConfigValue> {
        self.state.module_config.get(self.module)?.get(key)
    }

    pub fn config_str(&self, key: &str) -> Option<&str> {
        match self.config_value(key)? {
            ConfigValue::String(s) => Some(s),
            _ => None,
        }
    }

    pub fn config_int(&self, key: &str) -> Option<i64> {
        match self.config_value(key)? {
            ConfigValue::Int(n) => Some(*n),
            _ => None,
        }
    }

    pub fn config_bool(&self, key: &str) -> Option<bool> {
        match self.config_value(key)? {
            ConfigValue::Bool(b) => Some(*b),
            _ => None,
        }
    }
}

/// The JSON body as an object (empty if the body is missing or is not an object): it reads the
/// extension fields, which the typed DTO of the route does not know.
pub fn body_map(body: &Bytes) -> crate::JsonMap {
    match serde_json::from_slice(body) {
        Ok(serde_json::Value::Object(m)) => m,
        _ => crate::JsonMap::new(),
    }
}

pub fn path_map(raw: &RawPathParams) -> HashMap<String, String> {
    raw.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect()
}

pub fn parse_json<T: DeserializeOwned>(bytes: &[u8]) -> Result<T, ApiError> {
    // A missing body equals `{}`: missing required fields still fail validation
    let bytes: &[u8] = if bytes.iter().all(u8::is_ascii_whitespace) { b"{}" } else { bytes };
    serde_json::from_slice(bytes).map_err(|e| ApiError::unprocessable(crate::tr!("core.invalid_body", error = e)))
}

pub fn parse_uuid(raw: &str) -> Result<Uuid, ApiError> {
    Uuid::parse_str(raw).map_err(|_| ApiError::unprocessable(crate::tr!("core.invalid_id")))
}

pub fn json_response<T: Serialize>(status: u16, value: &T) -> Response {
    (StatusCode::from_u16(status).unwrap_or(StatusCode::OK), Json(value)).into_response()
}

pub fn no_content() -> Response {
    StatusCode::NO_CONTENT.into_response()
}

/// Response without a body, with the given status (for example 202 Accepted).
pub fn empty_response(status: u16) -> Response {
    StatusCode::from_u16(status).unwrap_or(StatusCode::NO_CONTENT).into_response()
}
