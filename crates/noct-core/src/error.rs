use axum::{
    Json,
    http::{HeaderValue, StatusCode, header},
    response::{IntoResponse, Response},
};
use serde_json::json;

/// What an anonymous caller must do to read content that exists but is gated.
/// Serialized as `requires` in the `access_required` body. Only `Login` exists today;
/// a later value (for example a password) extends this enum, not the response shape.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AccessRequirement {
    Login,
}

impl AccessRequirement {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Login => "login",
        }
    }
}

/// Error returned to the client as `{"detail": "..."}` (same shape as API v1).
#[derive(Debug, Clone)]
pub struct ApiError {
    pub status: StatusCode,
    pub detail: String,
    pub retry_after: Option<u64>,
    /// Stable marker for the client, in the body as `code` (absent if not set).
    pub code: Option<&'static str>,
    /// Set only by `access_required`: emitted as `requires` in the body.
    pub requires: Option<AccessRequirement>,
}

impl ApiError {
    pub fn new(status: u16, detail: impl Into<String>) -> Self {
        Self {
            status: StatusCode::from_u16(status).unwrap_or(StatusCode::INTERNAL_SERVER_ERROR),
            detail: detail.into(),
            retry_after: None,
            code: None,
            requires: None,
        }
    }
    pub fn with_code(mut self, code: &'static str) -> Self {
        self.code = Some(code);
        self
    }
    pub fn bad_request(detail: impl Into<String>) -> Self {
        Self::new(400, detail)
    }
    pub fn unauthorized(detail: impl Into<String>) -> Self {
        Self::new(401, detail)
    }
    pub fn forbidden(detail: impl Into<String>) -> Self {
        Self::new(403, detail)
    }
    pub fn not_found(detail: impl Into<String>) -> Self {
        Self::new(404, detail)
    }
    pub fn conflict(detail: impl Into<String>) -> Self {
        Self::new(409, detail)
    }
    pub fn unprocessable(detail: impl Into<String>) -> Self {
        Self::new(422, detail)
    }
    pub fn too_many_requests(retry_after: u64) -> Self {
        Self {
            status: StatusCode::TOO_MANY_REQUESTS,
            detail: crate::tr!("core.too_many_requests"),
            retry_after: Some(retry_after),
            code: None,
            requires: None,
        }
    }
    /// The one response shape for "this exists, but you need access": `401` with
    /// `{"code": "access_required", "requires": ...}`.
    pub fn access_required(requires: AccessRequirement) -> Self {
        let mut e = Self::unauthorized(crate::tr!("core.access_required")).with_code("access_required");
        e.requires = Some(requires);
        e
    }
    /// The real detail goes to the logs, never to the client.
    pub fn internal(err: impl std::fmt::Display) -> Self {
        tracing::error!(error = %err, "errore interno");
        Self::new(500, crate::tr!("core.internal_error"))
    }
}

impl From<sqlx::Error> for ApiError {
    fn from(err: sqlx::Error) -> Self {
        Self::internal(err)
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        let mut body = json!({ "detail": self.detail });
        if let Some(code) = self.code {
            body["code"] = code.into();
        }
        if let Some(requires) = self.requires {
            body["requires"] = requires.as_str().into();
        }
        let mut res = (self.status, Json(body)).into_response();
        if let Some(secs) = self.retry_after
            && let Ok(v) = HeaderValue::from_str(&secs.to_string())
        {
            res.headers_mut().insert(header::RETRY_AFTER, v);
        }
        res
    }
}
