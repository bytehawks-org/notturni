//! Consumers of the module jobs (`[jobs.*]` in module.toml).

use noct_core::{
    AppState,
    bus::{HandlerError, Message},
};
use uuid::Uuid;

pub async fn run(st: AppState, msg: Message) -> Result<(), HandlerError> {
    let id = msg
        .payload
        .get("job_id")
        .and_then(|v| v.as_str())
        .and_then(|s| Uuid::parse_str(s).ok())
        .ok_or_else(|| HandlerError::Permanent("payload senza `job_id` valido".into()))?;
    crate::run::run(&st, id).await.map_err(HandlerError::Retry)
}

pub async fn purge(st: AppState, _msg: Message) -> Result<(), HandlerError> {
    crate::run::purge(&st).await.map_err(HandlerError::Retry)
}
