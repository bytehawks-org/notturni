//! Handlers of the events the module subscribes to (`[events] subscribes`).
//! The function name derives from the subject: `sandbox.note.created` → `on_sandbox_note_created`.

use noct_core::{
    AppState,
    bus::{HandlerError, Message},
};

pub async fn on_sandbox_note_created(st: AppState, msg: Message) -> Result<(), HandlerError> {
    st.services
        .cache
        .set("sandbox:last_created", &msg.payload.to_string(), None)
        .await
        .map_err(|e| HandlerError::Retry(e.to_string()))
}
