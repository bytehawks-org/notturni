//! Which spaces are shared with federated instances (design section 8).
//!
//! A space is effectively shared when its current owner chose it **and** anyone may list it and index
//! it. Everything is checked at query time, so a change of the space applies to the next search: no
//! cache epoch of this instance has to change. [`shared_posts_condition`] is the only filter that may
//! select content for a remote instance.

use crate::{FederationSpaceSharing, FederationSpaceSharingIn, store::By};
use noct_audit::{Entry, user_actor};
use noct_blogs::rules::experimental_feature_for;
use noct_core::{ApiError, AppState, BlogRef, RouteCtx, can_view_blog, load_blog};
use noct_posts::{LISTABLE_BLOG, POST_INDEXABLE, VISIBLE_SQL, portal_noindex};
use serde_json::json;
use sqlx::{FromRow, PgConnection};
use uuid::Uuid;

/// Every value of the `space_kind` and `space_display_mode` enums. A value that is missing here is
/// never shared.
const KINDS: [&str; 3] = ["blog", "wiki", "docs"];
const DISPLAY_MODES: [&str; 3] = ["feed", "wiki", "docs"];

/// The names that need no experimental feature, or one that is enabled on this instance.
fn enabled(st: &AppState, names: &[&'static str]) -> Vec<&'static str> {
    names
        .iter()
        .copied()
        .filter(|name| experimental_feature_for(name).is_none_or(|feature| st.config.feature_enabled(feature)))
        .collect()
}

fn sql_list(names: &[&str]) -> String {
    names.iter().map(|n| format!("'{n}'")).collect::<Vec<_>>().join(", ")
}

/// SQL condition on a space (alias `b`) that is effectively shared. It contains constants only.
pub async fn shared_spaces_condition(st: &AppState) -> Result<String, ApiError> {
    // a portal closed to search engines shares nothing
    if portal_noindex(st).await? {
        return Ok("FALSE".into());
    }
    Ok(format!(
        "({LISTABLE_BLOG} AND b.search_indexing_enabled
          AND b.kind::text IN ({}) AND b.display_mode::text IN ({})
          AND EXISTS (SELECT 1 FROM federation_space_settings fs
                      WHERE fs.blog_id = b.id AND fs.shared AND fs.owner_id = b.owner_id))",
        sql_list(&enabled(st, &KINDS)),
        sql_list(&enabled(st, &DISPLAY_MODES)),
    ))
}

/// SQL condition on the posts that a remote instance may receive (aliases `p` and `b`, joined on
/// `b.id = p.blog_id`): public posts of effectively shared spaces that do not opt out of search
/// indexing. Wrapped in parentheses, so it can be combined with any other filter.
pub async fn shared_posts_condition(st: &AppState) -> Result<String, ApiError> {
    let spaces = shared_spaces_condition(st).await?;
    Ok(format!("({spaces} AND {VISIBLE_SQL} AND {POST_INDEXABLE})"))
}

/// An effectively shared space.
#[derive(Debug, Clone, PartialEq, Eq, FromRow)]
pub struct SharedSpace {
    pub id: Uuid,
    pub slug: String,
}

/// The effectively shared spaces, by slug.
pub async fn shared_spaces(st: &AppState) -> Result<Vec<SharedSpace>, ApiError> {
    let condition = shared_spaces_condition(st).await?;
    Ok(sqlx::query_as(&format!("SELECT b.id, b.slug FROM blogs b WHERE {condition} ORDER BY b.slug"))
        .fetch_all(&st.db)
        .await?)
}

/// The state of a space and the stored choice.
#[derive(FromRow)]
struct Facts {
    owner_id: Uuid,
    deleted: bool,
    is_suspended: bool,
    is_paused: bool,
    public: bool,
    listable: bool,
    search_indexing_enabled: bool,
    kind: String,
    display_mode: String,
    shared: Option<bool>,
    chosen_by_owner: Option<Uuid>,
}

impl Facts {
    /// Reads the facts and locks the space, so that its owner cannot change before the commit.
    async fn lock(conn: &mut PgConnection, blog: Uuid) -> Result<Self, ApiError> {
        sqlx::query("SELECT id FROM blogs WHERE id = $1 FOR NO KEY UPDATE").bind(blog).execute(&mut *conn).await?;
        sqlx::query_as(&format!(
            "SELECT b.owner_id, b.deleted_at IS NOT NULL AS deleted, b.is_suspended, b.is_paused,
                    b.visibility = 'public' AS public, ({LISTABLE_BLOG}) AS listable, b.search_indexing_enabled,
                    b.kind::text AS kind, b.display_mode::text AS display_mode,
                    fs.shared, fs.owner_id AS chosen_by_owner
             FROM blogs b LEFT JOIN federation_space_settings fs ON fs.blog_id = b.id WHERE b.id = $1"
        ))
        .bind(blog)
        .fetch_optional(conn)
        .await?
        .ok_or_else(not_found)
    }

    /// Why the space cannot be shared, whatever the choice of the owner.
    fn obstacle(&self, st: &AppState, noindex: bool) -> Option<&'static str> {
        let kind_enabled = enabled(st, &KINDS).contains(&self.kind.as_str())
            && enabled(st, &DISPLAY_MODES).contains(&self.display_mode.as_str());
        if self.deleted {
            Some("deleted")
        } else if self.is_suspended {
            Some("suspended")
        } else if self.is_paused {
            Some("paused")
        } else if !self.public || !self.listable {
            Some("not_public")
        } else if noindex || !self.search_indexing_enabled {
            Some("search_indexing_off")
        } else if !kind_enabled {
            Some("experimental_kind")
        } else {
            None
        }
    }

    /// The choice counts only if the current owner made it.
    fn chosen(&self) -> bool {
        self.shared == Some(true) && self.chosen_by_owner == Some(self.owner_id)
    }

    fn view(&self, st: &AppState, noindex: bool) -> FederationSpaceSharing {
        let shared = self.chosen();
        let reason = self.obstacle(st, noindex).or_else(|| {
            if shared {
                None
            } else if self.shared == Some(true) {
                Some("owner_changed")
            } else {
                Some("not_enabled")
            }
        });
        FederationSpaceSharing { shared, effective: reason.is_none(), reason: reason.map(Into::into) }
    }
}

/// Stores the choice of the owner in `facts` and audits it, if it differs from the stored one.
async fn save(
    conn: &mut PgConnection,
    by: &By,
    blog: Uuid,
    facts: &mut Facts,
    shared: bool,
    user: Uuid,
    source: &str,
) -> Result<(), ApiError> {
    if facts.shared == Some(shared) && facts.chosen_by_owner == Some(facts.owner_id) {
        return Ok(());
    }
    sqlx::query(
        "INSERT INTO federation_space_settings (blog_id, shared, owner_id, updated_by) VALUES ($1, $2, $3, $4)
         ON CONFLICT (blog_id) DO UPDATE SET shared = EXCLUDED.shared, owner_id = EXCLUDED.owner_id,
             updated_by = EXCLUDED.updated_by, updated_at = now()",
    )
    .bind(blog)
    .bind(shared)
    .bind(facts.owner_id)
    .bind(user)
    .execute(&mut *conn)
    .await?;
    let payload = json!({"shared": {"from": facts.shared, "to": shared}, "source": source});
    let entry = Entry {
        action: "federation.space_sharing_changed",
        actor: by.actor.clone(),
        target: Some(("blog", blog)),
        blog_id: Some(blog),
        meta: &by.meta,
        payload,
    };
    noct_audit::record(conn, entry).await.map_err(ApiError::internal)?;
    facts.shared = Some(shared);
    facts.chosen_by_owner = Some(facts.owner_id);
    Ok(())
}

/// Default of a `solo` instance that asks to join or accepts a request: the primary space is shared.
/// Only if no choice is stored, the space can be shared now and `user`, who asks or accepts, owns it.
pub(crate) async fn share_primary_on_join(st: &AppState, by: &By, user: Uuid) -> Result<(), ApiError> {
    if !st.is_solo() {
        return Ok(());
    }
    let noindex = portal_noindex(st).await?;
    let mut tx = st.db.begin().await?;
    let primary: Option<Uuid> = sqlx::query_scalar("SELECT primary_blog_id FROM platform_config WHERE id = 1")
        .fetch_optional(&mut *tx)
        .await?
        .flatten();
    let Some(blog) = primary else { return Ok(()) };
    let mut facts = Facts::lock(&mut tx, blog).await?;
    if facts.shared.is_none() && facts.owner_id == user && facts.obstacle(st, noindex).is_none() {
        save(&mut tx, by, blog, &mut facts, true, user, "solo_join_default").await?;
    }
    tx.commit().await?;
    Ok(())
}

fn not_found() -> ApiError {
    ApiError::not_found("Blog non trovato.")
}

/// The space of the route and the caller, only if the caller owns it. Platform administrators and
/// collaborators get 403; whoever cannot see the space gets 404.
async fn owned_space(ctx: &RouteCtx) -> Result<(BlogRef, Uuid), ApiError> {
    let user = ctx.actor.as_ref().ok_or_else(|| ApiError::unauthorized("Not authenticated"))?.user_id;
    let slug = ctx.path.get("slug").ok_or_else(not_found)?;
    let blog = load_blog(&ctx.state, slug).await?.ok_or_else(not_found)?;
    if blog.owner_id != user {
        if !can_view_blog(&ctx.state, Some(user), &blog).await? {
            return Err(not_found());
        }
        return Err(denied());
    }
    Ok((blog, user))
}

fn denied() -> ApiError {
    ApiError::forbidden("Solo il proprietario può gestire la condivisione federata.")
}

pub async fn space_sharing(ctx: RouteCtx) -> Result<FederationSpaceSharing, ApiError> {
    let (blog, user) = owned_space(&ctx).await?;
    let st = &ctx.state;
    let noindex = portal_noindex(st).await?;
    let mut tx = st.db.begin().await?;
    let facts = Facts::lock(&mut tx, blog.id).await?;
    if facts.owner_id != user {
        return Err(denied());
    }
    Ok(facts.view(st, noindex))
}

pub async fn update_space_sharing(
    ctx: RouteCtx,
    body: FederationSpaceSharingIn,
) -> Result<FederationSpaceSharing, ApiError> {
    let (blog, user) = owned_space(&ctx).await?;
    let st = &ctx.state;
    let noindex = portal_noindex(st).await?;
    let mut tx = st.db.begin().await?;
    let mut facts = Facts::lock(&mut tx, blog.id).await?;
    // read again under the lock: the space may have been transferred meanwhile
    if facts.owner_id != user {
        return Err(denied());
    }
    // switching off always works
    if body.shared
        && let Some(reason) = facts.obstacle(st, noindex)
    {
        let detail = format!("Lo spazio non può essere condiviso: {reason}.");
        return Err(ApiError::conflict(detail).with_code("space_not_shareable"));
    }
    let actor = user_actor(&mut tx, user).await.map_err(ApiError::internal)?;
    let by = By { actor, meta: ctx.meta.clone() };
    save(&mut tx, &by, blog.id, &mut facts, body.shared, user, "owner").await?;
    tx.commit().await?;
    Ok(facts.view(st, noindex))
}
