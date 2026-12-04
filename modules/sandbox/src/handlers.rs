//! Handler `custom`: la sola logica scritta a mano del modulo.

use crate::{Echo, RequestEcho};
use noct_core::{ApiError, RouteCtx};

pub async fn echo(ctx: RouteCtx) -> Result<Echo, ApiError> {
    let word = ctx.path.get("word").cloned().unwrap_or_default();
    let greeting = ctx.config_str("greeting").unwrap_or("hello").to_string();
    Ok(Echo { word: word.to_uppercase(), greeting })
}

/// Returns the method and the original URI of the request, as `RouteCtx` exposes them.
pub async fn echo_request(ctx: RouteCtx) -> Result<RequestEcho, ApiError> {
    Ok(RequestEcho {
        method: ctx.method.to_string(),
        path: ctx.uri.path().to_string(),
        query: ctx.uri.query().map(str::to_string),
        slug: ctx.path.get("slug").cloned().unwrap_or_default(),
    })
}

pub async fn admin_ping(_ctx: RouteCtx) -> Result<(), ApiError> {
    Ok(())
}
