//! Personal data of the module: export and erasure sections (`gdpr` module).

use async_trait::async_trait;
use noct_core::Timestamp;
use noct_core::{ApiError, AppState, JsonMap, PersonalData, StoredObject};
use serde_json::{Value, json};
use sqlx::PgConnection;
use std::sync::Arc;
use uuid::Uuid;

pub fn all() -> Vec<Arc<dyn PersonalData>> {
    vec![Arc::new(Provider)]
}

struct Provider;

fn sections(v: Value) -> JsonMap {
    v.as_object().cloned().unwrap_or_default()
}

#[async_trait]
impl PersonalData for Provider {
    fn module(&self) -> &'static str {
        "newsletter"
    }

    async fn export(&self, st: &AppState, user: Uuid) -> Result<JsonMap, ApiError> {
        let rows: Vec<(Option<Uuid>, String, String, Option<Timestamp>)> = sqlx::query_as(
            "SELECT blog_id, email, status::text, confirmed_at FROM newsletter_subscribers WHERE user_id = $1 ORDER BY created_at",
        )
        .bind(user)
        .fetch_all(&st.db)
        .await?;
        // Tenant SMTP set by the user (`newsletter_smtp_user`) and by the blogs they configured
        // (`newsletter_smtp_blog`, `configured_by_id`). The password is never exported.
        let user_smtp: Option<(String, i32, Option<String>, String)> =
            sqlx::query_as("SELECT host, port, username, from_email FROM newsletter_smtp_user WHERE user_id = $1")
                .bind(user)
                .fetch_optional(&st.db)
                .await?;
        let blog_smtp: Vec<(Uuid, String, i32, Option<String>, String)> = sqlx::query_as(
            "SELECT blog_id, host, port, username, from_email FROM newsletter_smtp_blog WHERE configured_by_id = $1 ORDER BY blog_id",
        )
        .bind(user)
        .fetch_all(&st.db)
        .await?;
        let smtp = json!({
            "user": user_smtp.map(|(host, port, username, from_email)| {
                json!({"host": host, "port": port, "username": username, "from_email": from_email})
            }),
            "blogs": blog_smtp.into_iter().map(|(blog_id, host, port, username, from_email)| {
                json!({"blog_id": blog_id, "host": host, "port": port, "username": username, "from_email": from_email})
            }).collect::<Vec<_>>(),
        });
        Ok(sections(json!({
            "newsletter_subscriptions": rows.into_iter().map(|(blog_id, email, status, confirmed_at)| {
                json!({"blog_id": blog_id, "email": email, "status": status, "confirmed_at": confirmed_at})
            }).collect::<Vec<_>>(),
            "newsletter_smtp": smtp,
        })))
    }

    /// The subscriptions linked to the account: whoever wants to stay subscribed can do so again, without an account.
    async fn erase(&self, conn: &mut PgConnection, _: &AppState, user: Uuid) -> Result<Vec<StoredObject>, ApiError> {
        sqlx::query("DELETE FROM newsletter_subscribers WHERE user_id = $1").bind(user).execute(&mut *conn).await?;
        // Only rows the user entered: their own SMTP row and the blog rows they configured.
        // Passwords live in the same rows, so there are no storage objects to delete.
        sqlx::query("DELETE FROM newsletter_smtp_user WHERE user_id = $1").bind(user).execute(&mut *conn).await?;
        sqlx::query("DELETE FROM newsletter_smtp_blog WHERE configured_by_id = $1")
            .bind(user)
            .execute(&mut *conn)
            .await?;
        Ok(Vec::new())
    }
}
