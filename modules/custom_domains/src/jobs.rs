//! Periodic jobs (`[jobs.*]` in module.toml).

use noct_core::{
    AppState,
    bus::{HandlerError, Message},
};

/// Aligns the Kubernetes Ingress resources with the active Space domains ([`crate::k8s`]).
pub async fn tls(st: AppState, _msg: Message) -> Result<(), HandlerError> {
    crate::k8s::reconcile(&st).await.map(|_| ()).map_err(HandlerError::Retry)
}
