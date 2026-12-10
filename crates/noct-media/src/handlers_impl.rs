use crate::{
    CoverImageUpdate, MediaBulkDelete, MediaBulkDeleteOut, MediaEdit, MediaFileUpdate, MediaLibraryOut, MediaUploaded,
    edit::{self, Edit},
    metadata, private,
    upload::{self, FAVICON_TYPES, MAX_FAVICON_BYTES, MAX_MEDIA_BYTES, MEDIA_TYPES, Upload},
    usage::{self, Usage},
    variants::{self, EditError, PrepareError, Prepared},
};
use axum::http::header::CONTENT_TYPE;
use bytes::Bytes;
use noct_audit::Entry;
use noct_core::Timestamp;
use noct_core::{
    ApiError, AppState, BlogRef, JsonMap, RouteCtx, body_map, membership_role, parse_uuid, permalink::Permalinks,
    revalidate,
};
use noct_posts::rules::{MAX_TAGS_PER_POST, normalize_tags, validate_categories};
use serde::Deserialize;
use serde_json::{Value, json};
use sqlx::{FromRow, Postgres, QueryBuilder};
use std::collections::{BTreeSet, HashMap, HashSet};
use tokio::sync::Semaphore;
use uuid::Uuid;

/// Decodings and re-encodings at the same time across the whole process: limits the memory peak.
static IMAGE_JOBS: Semaphore = Semaphore::const_new(2);
/// Above this size, moderation receives the largest WebP variant instead of the file.
const MODERATION_MAX_BYTES: usize = 4 * 1024 * 1024;

fn blog(ctx: &RouteCtx) -> Result<&BlogRef, ApiError> {
    ctx.blog.as_ref().ok_or_else(|| ApiError::internal("scope del blog assente"))
}

fn user(ctx: &RouteCtx) -> Result<Uuid, ApiError> {
    ctx.actor
        .as_ref()
        .map(|a| a.user_id)
        .ok_or_else(|| ApiError::unauthorized(noct_core::tr!("media.not_authenticated")))
}

/// Only the owner manages the cover and the favicon.
fn owner_only(ctx: &RouteCtx) -> Result<&BlogRef, ApiError> {
    let b = blog(ctx)?;
    if b.owner_id != user(ctx)? {
        return Err(ApiError::forbidden(noct_core::tr!("media.owner_only")));
    }
    Ok(b)
}

async fn read_identity_upload(ctx: &RouteCtx) -> Result<(Upload, bool), ApiError> {
    let ct = ctx.headers.get(CONTENT_TYPE).and_then(|v| v.to_str().ok());
    upload::read_identity_file(ct, ctx.body.clone()).await
}

/// Checks the maximum space per blog (`platform_config.max_blog_storage_mb`): sum of the
/// media already in the library plus the new file. No limit if it is not set.
async fn assert_quota(st: &AppState, blog: Uuid, extra: usize) -> Result<(), ApiError> {
    let Some(limit_mb) = noct_platform::get(&st.db).await?.max_blog_storage_mb else {
        return Ok(());
    };
    let used: i64 =
        sqlx::query_scalar("SELECT COALESCE(sum(size_bytes), 0)::bigint FROM media_files WHERE blog_id = $1")
            .bind(blog)
            .fetch_one(&st.db)
            .await?;
    if used + extra as i64 > i64::from(limit_mb) * 1024 * 1024 {
        return Err(ApiError::new(413, noct_core::tr!("media.quota_exceeded", limit = limit_mb)));
    }
    Ok(())
}

struct Stored {
    key: String,
    url: String,
    content_type: String,
    size: usize,
    is_sensitive: bool,
}

async fn read_content_upload(ctx: &RouteCtx) -> Result<(Upload, bool), ApiError> {
    let ct = ctx.headers.get(CONTENT_TYPE).and_then(|v| v.to_str().ok());
    upload::read_content_file(ct, ctx.body.clone()).await
}

/// Validates, reduces if needed, strips the metadata (unless `keep_original`), checks the quota, saves to the storage and classifies an image of
/// contenuto.
async fn store_content_image(st: &AppState, b: &BlogRef, up: &Upload, keep_original: bool) -> Result<Stored, ApiError> {
    let ext = upload::check_image(up, MEDIA_TYPES, MAX_MEDIA_BYTES, "PNG, JPEG, WEBP o GIF", "25 MiB")?;
    // Responsive WebP variants (GIFs stay as they are: they may be animated). Decoding and
    // resizing weigh on the CPU: outside the runtime thread.
    let (prepared, clean) = if ext == "gif" {
        (None, None)
    } else {
        let data = up.data.clone();
        let permit = IMAGE_JOBS.acquire().await.map_err(ApiError::internal)?;
        // The permit enters the closure: it stays busy even if the request is cancelled
        let job = tokio::task::spawn_blocking(move || {
            let _permit = permit;
            variants::prepare(&data, keep_original).map(|prepared| {
                // The reduced copy is born without metadata; a file saved as it is must be cleaned
                let resized = prepared.as_ref().is_some_and(|p| p.resized.is_some());
                let clean = if keep_original || resized { None } else { metadata::strip(&data) };
                (prepared, clean)
            })
        });
        match job.await.map_err(ApiError::internal)? {
            Ok(p) => p,
            Err(PrepareError::TooLarge) => {
                return Err(ApiError::bad_request(noct_core::tr!(
                    "media.too_many_pixels",
                    megapixels = variants::MAX_PIXELS / 1_000_000
                )));
            }
        }
    };
    let cleaned = clean.map(|data| Upload {
        filename: up.filename.clone(),
        content_type: up.content_type.clone(),
        data: Bytes::from(data),
    });
    store_image(st, b, cleaned.as_ref().unwrap_or(up), ext, prepared).await
}

/// Second half of the pipeline, shared by uploads and edits: quota, storage and moderation.
/// `up` is the source file; a `resized` rendition in `prepared` replaces its bytes.
async fn store_image(
    st: &AppState,
    b: &BlogRef,
    up: &Upload,
    ext: &str,
    mut prepared: Option<Prepared>,
) -> Result<Stored, ApiError> {
    let data = prepared.as_mut().and_then(|p| p.resized.take()).map_or_else(|| up.data.clone(), Bytes::from);
    let total = data.len() + prepared.as_ref().map_or(0, |p| p.variants.iter().map(|v| v.data.len()).sum());
    assert_quota(st, b.id, total).await?;
    // non-public spaces keep their media under `privdata`, served only by the API (see `private`)
    let (key, url) = private::placed(
        st,
        &b.visibility,
        &upload::media_key(&st.config.site_slug, b.owner_id, b.id, ext, prepared.as_ref().map(|p| (p.width, p.height))),
    );
    let bucket = &st.config.storage.bucket_content;
    st.services.storage.put(bucket, &key, data.clone(), &up.content_type).await.map_err(ApiError::internal)?;
    let mut largest = None;
    if let Some(p) = prepared {
        for (i, v) in p.variants.into_iter().enumerate() {
            let bytes = Bytes::from(v.data);
            // The first variant is the widest
            if i == 0 {
                largest = Some(bytes.clone());
            }
            if let Some(vkey) = variants::variant_key(&key, v.width) {
                st.services.storage.put(bucket, &vkey, bytes, "image/webp").await.map_err(ApiError::internal)?;
            }
        }
    }
    // Classification belongs to the optional module `image_moderation`: when off, no check
    let is_sensitive = if st.module_enabled("image_moderation") {
        let threshold = noct_platform::get(&st.db).await?.moderation_threshold;
        let (sample, name, content_type) = match largest {
            Some(webp) if data.len() > MODERATION_MAX_BYTES => {
                let stem = up.filename.rsplit_once('.').map_or(up.filename.as_str(), |(stem, _)| stem);
                (webp, format!("{stem}.webp"), "image/webp")
            }
            _ => (data, up.filename.clone(), up.content_type.as_str()),
        };
        st.services.moderation.classify(sample, &name, content_type, Some(threshold)).await
    } else {
        false
    };
    Ok(Stored { url, key, content_type: up.content_type.clone(), size: total, is_sensitive })
}

async fn insert_media(st: &AppState, blog: Uuid, uploader: Uuid, s: &Stored) -> Result<Uuid, ApiError> {
    Ok(sqlx::query_scalar(
        "INSERT INTO media_files (blog_id, uploader_id, object_key, url, content_type, size_bytes, is_sensitive)
         VALUES ($1, $2, $3, $4, $5, $6, $7) RETURNING id",
    )
    .bind(blog)
    .bind(uploader)
    .bind(&s.key)
    .bind(&s.url)
    .bind(&s.content_type)
    .bind(s.size as i64)
    .bind(s.is_sensitive)
    .fetch_one(&st.db)
    .await?)
}

/// An image added to the library of `blog` outside an HTTP upload (content import): same checks,
/// variants, metadata cleaning, quota and moderation as [`upload_media`]. Returns `(media_id, url)`.
pub async fn import_image(
    st: &AppState,
    blog: &BlogRef,
    uploader: Uuid,
    filename: &str,
    data: Bytes,
) -> Result<(Uuid, String), ApiError> {
    let content_type =
        upload::sniff(&data).ok_or_else(|| ApiError::bad_request(noct_core::tr!("media.undecodable")))?.to_string();
    let up = Upload { filename: filename.to_string(), content_type, data };
    let stored = store_content_image(st, blog, &up, false).await?;
    let media_id = insert_media(st, blog.id, uploader, &stored).await?;
    Ok((media_id, stored.url))
}

pub async fn upload_media(ctx: RouteCtx) -> Result<MediaUploaded, ApiError> {
    let st = &ctx.state;
    let (up, keep_original) = read_content_upload(&ctx).await?;
    let stored = store_content_image(st, blog(&ctx)?, &up, keep_original).await?;
    let media_id = insert_media(st, blog(&ctx)?.id, user(&ctx)?, &stored).await?;
    Ok(MediaUploaded { url: stored.url, is_sensitive: stored.is_sensitive, media_id: Some(media_id) })
}

// ---- edit -------------------------------------------------------------------------------------------

#[derive(FromRow)]
struct EditSource {
    object_key: Option<String>,
    alt_text: String,
    title: String,
    caption: Option<String>,
    categories: Vec<String>,
    tags: Vec<String>,
    is_sensitive: bool,
}

fn edit_error(e: EditError) -> ApiError {
    match e {
        EditError::TooLarge => ApiError::bad_request(noct_core::tr!(
            "media.too_many_pixels",
            megapixels = variants::MAX_PIXELS / 1_000_000
        )),
        EditError::Animated => ApiError::bad_request(noct_core::tr!("media.animated_not_editable")),
        EditError::Undecodable => ApiError::bad_request(noct_core::tr!("media.undecodable")),
        EditError::EmptyCrop => ApiError::bad_request(noct_core::tr!("media.crop_empty")),
        EditError::Encoding => ApiError::bad_request(noct_core::tr!("media.encoding_failed")),
    }
}

/// Creates an edited copy of a library image. The source row and object are never modified.
/// The body is read from the raw JSON: `null` and wrong types must fail instead of being ignored.
pub async fn edit_media(ctx: RouteCtx, _body: MediaEdit) -> Result<MediaUploaded, ApiError> {
    let st = &ctx.state;
    let b = blog(&ctx)?;
    let uid = user(&ctx)?;
    let id = parse_uuid(ctx.path.get("media_id").map(String::as_str).unwrap_or_default())?;
    let raw = body_map(&ctx.body);
    let operations = Edit::parse(&raw).map_err(ApiError::bad_request)?;
    let use_as_cover = edit::flag(&raw, "use_as_cover")
        .ok_or_else(|| ApiError::bad_request(noct_core::tr!("media.use_as_cover_invalid")))?;
    if use_as_cover {
        owner_only(&ctx)?;
    }
    let source: EditSource = sqlx::query_as(
        "SELECT object_key, alt_text, title, caption, categories, tags, is_sensitive
         FROM media_files WHERE id = $1 AND blog_id = $2",
    )
    .bind(id)
    .bind(b.id)
    .fetch_optional(&st.db)
    .await?
    .ok_or_else(|| ApiError::not_found(noct_core::tr!("media.not_found")))?;
    let key = source
        .object_key
        .as_deref()
        .ok_or_else(|| ApiError::bad_request(noct_core::tr!("media.post_import_not_editable")))?;

    // the permit is taken before the download: waiting requests must not hold the source file
    let permit = IMAGE_JOBS.acquire().await.map_err(ApiError::internal)?;
    let data = st
        .services
        .storage
        .get(&st.config.storage.bucket_content, key)
        .await
        .map_err(ApiError::internal)?
        .ok_or_else(|| ApiError::not_found(noct_core::tr!("media.file_missing")))?
        .data;
    // the type comes from the bytes: the copy keeps the native format of the source
    let (content_type, ext) = upload::sniff(&data)
        .and_then(|real| MEDIA_TYPES.iter().find(|(ct, _)| *ct == real))
        .ok_or_else(|| edit_error(EditError::Undecodable))?;
    if *ext == "gif" {
        return Err(ApiError::bad_request(noct_core::tr!("media.gif_not_editable")));
    }
    // the permit moves into the closure: it stays taken even if the request is cancelled
    let job = tokio::task::spawn_blocking(move || {
        let _permit = permit;
        variants::render_edit(&data, &operations).map(|prepared| (data, prepared))
    });
    let (data, prepared) = job.await.map_err(ApiError::internal)?.map_err(edit_error)?;
    if prepared.resized.as_ref().is_some_and(|main| main.len() > MAX_MEDIA_BYTES) {
        return Err(ApiError::bad_request(noct_core::tr!("media.edited_too_large")));
    }
    let file = Upload {
        filename: key.rsplit('/').next().unwrap_or(key).to_string(),
        content_type: (*content_type).to_string(),
        data,
    };
    let mut stored = store_image(&ctx.state, blog(&ctx)?, &file, ext, Some(prepared)).await?;
    stored.is_sensitive |= source.is_sensitive;

    let mut tx = st.db.begin().await?;
    let media_id: Uuid = sqlx::query_scalar(
        "INSERT INTO media_files (blog_id, uploader_id, object_key, url, content_type, size_bytes, is_sensitive,
                                  alt_text, title, caption, categories, tags)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12) RETURNING id",
    )
    .bind(b.id)
    .bind(uid)
    .bind(&stored.key)
    .bind(&stored.url)
    .bind(&stored.content_type)
    .bind(stored.size as i64)
    .bind(stored.is_sensitive)
    .bind(&source.alt_text)
    .bind(&source.title)
    .bind(&source.caption)
    .bind(&source.categories)
    .bind(&source.tags)
    .fetch_one(&mut *tx)
    .await?;
    if use_as_cover {
        // unlike a new upload, the cover keeps its alt text and categories (and so their warning)
        sqlx::query(
            "UPDATE blogs SET cover_image_url = $2,
                    cover_image_is_sensitive = $3 OR cardinality(cover_image_categories) > 0,
                    cover_image_focus_y = 50, updated_at = now() WHERE id = $1",
        )
        .bind(b.id)
        .bind(&stored.url)
        .bind(stored.is_sensitive)
        .execute(&mut *tx)
        .await?;
    }
    tx.commit().await?;
    if use_as_cover {
        st.services.revalidate.spawn(vec![revalidate::blog(&b.slug)]);
    }
    Ok(MediaUploaded { url: stored.url, is_sensitive: stored.is_sensitive, media_id: Some(media_id) })
}

// ---- libreria ---------------------------------------------------------------------------------------

#[derive(FromRow)]
struct MediaRow {
    id: Uuid,
    url: String,
    object_key: Option<String>,
    content_type: String,
    size_bytes: i64,
    alt_text: String,
    title: String,
    caption: Option<String>,
    categories: Vec<String>,
    tags: Vec<String>,
    is_sensitive: bool,
    uploader_username: Option<String>,
    created_at: Timestamp,
}

const MEDIA_SELECT: &str = "SELECT m.id, m.url, m.object_key, m.content_type, m.size_bytes, m.alt_text, m.title, \
    m.caption, m.categories, m.tags, m.is_sensitive, u.username AS uploader_username, m.created_at \
    FROM media_files m LEFT JOIN users u ON u.id = m.uploader_id";

/// Blogs the user owns or collaborates on.
async fn my_blogs(st: &AppState, user: Uuid) -> Result<HashSet<Uuid>, ApiError> {
    let ids: Vec<Uuid> = sqlx::query_scalar(
        "SELECT id FROM blogs WHERE owner_id = $1
         UNION SELECT blog_id FROM blog_memberships WHERE user_id = $1",
    )
    .bind(user)
    .fetch_all(&st.db)
    .await?;
    Ok(ids.into_iter().collect())
}

/// A post that shows the image, if the viewer belongs to its blog. Other posts must not
/// contribute any data (see [`Usage::to_json`]).
fn visible_post(used: &Usage, visible: &HashSet<Uuid>) -> Option<Uuid> {
    (matches!(used.kind, "post" | "post_cover") && used.blog_id.is_some_and(|b| visible.contains(&b)))
        .then_some(used.post_id)
        .flatten()
}

/// Effective tags of each post.
async fn post_tags(st: &AppState, posts: &[Uuid]) -> Result<HashMap<Uuid, Vec<String>>, ApiError> {
    let rows: Vec<(Uuid, String)> = sqlx::query_as(
        "SELECT pt.post_id, t.name::text FROM post_tags pt JOIN tags t ON t.id = pt.tag_id
         WHERE pt.post_id = ANY($1)",
    )
    .bind(posts)
    .fetch_all(&st.db)
    .await?;
    let mut out: HashMap<Uuid, Vec<String>> = HashMap::new();
    for (post, tag) in rows {
        out.entry(post).or_default().push(tag);
    }
    Ok(out)
}

/// `published_at` of the published posts among `posts`.
async fn published_at_of(st: &AppState, posts: &[Uuid]) -> Result<HashMap<Uuid, Timestamp>, ApiError> {
    let rows: Vec<(Uuid, Timestamp)> = sqlx::query_as(
        "SELECT id, published_at FROM posts WHERE id = ANY($1) AND status = 'published' AND published_at <= now()",
    )
    .bind(posts)
    .fetch_all(&st.db)
    .await?;
    Ok(rows.into_iter().collect())
}

/// API form of each row with all its references; the single source of `used_in` for every view.
async fn with_usages(st: &AppState, viewer: Uuid, rows: &[MediaRow]) -> Result<Vec<(Value, Vec<Usage>)>, ApiError> {
    let needles: Vec<String> = rows.iter().map(|r| usage::needle(&r.url, r.object_key.as_deref())).collect();
    let found = usage::find(&mut *st.db.acquire().await?, &needles).await?;
    let links = Permalinks::load(st).await?;
    let visible = my_blogs(st, viewer).await?;
    let posts: Vec<Uuid> = found.iter().flatten().filter_map(|u| visible_post(u, &visible)).collect();
    let tags_of = post_tags(st, &posts).await?;
    // one query for every listed image; the dates of published posts are public
    let used_posts: Vec<Uuid> =
        found.iter().flatten().filter(|u| matches!(u.kind, "post" | "post_cover")).filter_map(|u| u.post_id).collect();
    let published = published_at_of(st, &used_posts).await?;
    Ok(rows
        .iter()
        .zip(found)
        .map(|(r, used)| {
            let used_in: Vec<Value> = used.iter().map(|u| u.to_json(&links, &visible)).collect();
            let inherited: BTreeSet<&String> = used
                .iter()
                .filter_map(|u| visible_post(u, &visible))
                .filter_map(|post| tags_of.get(&post))
                .flatten()
                .filter(|tag| !r.tags.contains(tag))
                .collect();
            let first_used_at = used
                .iter()
                .filter(|u| matches!(u.kind, "post" | "post_cover"))
                .filter_map(|u| u.post_id.and_then(|p| published.get(&p)))
                .min();
            let item = json!({
                "id": r.id, "url": r.url, "content_type": r.content_type, "size_bytes": r.size_bytes,
                "alt_text": r.alt_text, "title": r.title, "caption": r.caption, "categories": r.categories,
                "is_sensitive": r.is_sensitive, "uploader_username": r.uploader_username,
                "tags": r.tags, "inherited_tags": inherited,
                "created_at": r.created_at, "first_used_at": first_used_at, "used_in": used_in,
            });
            (item, used)
        })
        .collect())
}

async fn media_out(st: &AppState, blog: &BlogRef, viewer: Uuid, rows: Vec<MediaRow>) -> Result<Vec<Value>, ApiError> {
    Ok(with_usages(st, viewer, &rows)
        .await?
        .into_iter()
        .map(|(mut item, used)| {
            let cover = used.iter().any(|u| u.kind == "blog_cover" && u.blog_id == Some(blog.id));
            item["used_as_blog_cover"] = Value::Bool(cover);
            item
        })
        .collect())
}

async fn library(st: &AppState, blog: &BlogRef, viewer: Uuid) -> Result<MediaLibraryOut, ApiError> {
    let rows: Vec<MediaRow> =
        sqlx::query_as(&format!("{MEDIA_SELECT} WHERE m.blog_id = $1 ORDER BY m.created_at DESC, m.id"))
            .bind(blog.id)
            .fetch_all(&st.db)
            .await?;
    let total_bytes = rows.iter().map(|r| r.size_bytes).sum();
    Ok(MediaLibraryOut { items: Value::Array(media_out(st, blog, viewer, rows).await?), total_bytes })
}

pub async fn list_media(ctx: RouteCtx) -> Result<MediaLibraryOut, ApiError> {
    let st = &ctx.state;
    let b = blog(&ctx)?;
    let uid = user(&ctx)?;
    if b.owner_id != uid && membership_role(st, uid, b.id).await?.is_none() {
        return Err(ApiError::forbidden(noct_core::tr!("media.collaborator_required")));
    }
    library(st, b, uid).await
}

pub async fn sync_media(ctx: RouteCtx) -> Result<MediaLibraryOut, ApiError> {
    let st = &ctx.state;
    let b = blog(&ctx)?;
    // One row per URL; a single sensitive citation is enough to mark the whole imported row
    sqlx::query(
        "WITH refs AS (
             SELECT pm.url, pm.alt_text, pm.categories, pm.is_sensitive, p.created_at, pm.position
             FROM post_media pm JOIN posts p ON p.id = pm.post_id WHERE p.blog_id = $1
         ), sens AS (
             SELECT url, bool_or(is_sensitive) AS is_sensitive FROM refs GROUP BY url
         )
         INSERT INTO media_files (blog_id, uploader_id, object_key, url, alt_text, categories, is_sensitive)
         SELECT $1, NULL, NULL, f.url, f.alt_text, f.categories, sens.is_sensitive
         FROM (SELECT DISTINCT ON (url) url, alt_text, categories FROM refs ORDER BY url, created_at, position) f
         JOIN sens ON sens.url = f.url
         ON CONFLICT (url) DO NOTHING",
    )
    .bind(b.id)
    .execute(&st.db)
    .await?;
    library(st, b, user(&ctx)?).await
}

async fn assert_in_blog(st: &AppState, blog: &BlogRef, id: Uuid) -> Result<(), ApiError> {
    sqlx::query_scalar::<_, Uuid>("SELECT id FROM media_files WHERE id = $1 AND blog_id = $2")
        .bind(id)
        .bind(blog.id)
        .fetch_optional(&st.db)
        .await?
        .map(|_| ())
        .ok_or_else(|| ApiError::not_found(noct_core::tr!("media.not_found")))
}

/// Optional `tags` of a PATCH body: `None` if absent, otherwise the normalized and sorted list.
/// Read from the raw JSON so that `null` fails instead of being ignored.
fn parse_tags(body: &JsonMap) -> Result<Option<Vec<String>>, String> {
    let Some(value) = body.get("tags") else { return Ok(None) };
    let raw: Vec<String> = Vec::deserialize(value).map_err(|_| noct_core::tr!("media.tags_not_list").to_string())?;
    let mut tags = normalize_tags(&raw)?;
    if tags.len() > MAX_TAGS_PER_POST {
        return Err(noct_core::tr!("media.tags_too_many", max = MAX_TAGS_PER_POST, found = tags.len()));
    }
    tags.sort();
    Ok(Some(tags))
}

pub async fn update_media(ctx: RouteCtx, body: MediaFileUpdate) -> Result<Value, ApiError> {
    let st = &ctx.state;
    let b = blog(&ctx)?;
    let id = parse_uuid(ctx.path.get("media_id").map(String::as_str).unwrap_or_default())?;
    assert_in_blog(st, b, id).await?;
    let categories = match &body.categories {
        Some(c) => Some(validate_categories(c).map_err(ApiError::bad_request)?),
        None => None,
    };
    let tags = parse_tags(&body_map(&ctx.body)).map_err(ApiError::bad_request)?;
    let cut = |s: &str| s.trim().chars().take(500).collect::<String>();
    let mut qb = QueryBuilder::<Postgres>::new("UPDATE media_files SET updated_at = now()");
    if let Some(v) = &body.alt_text {
        qb.push(", alt_text = ").push_bind(cut(v));
    }
    if let Some(v) = &body.title {
        qb.push(", title = ").push_bind(v.trim().to_string());
    }
    if let Some(v) = &body.caption {
        qb.push(", caption = ").push_bind(Some(cut(v)).filter(|c| !c.is_empty()));
    }
    if let Some(v) = categories {
        qb.push(", categories = ").push_bind(v);
    }
    if let Some(v) = tags {
        qb.push(", tags = ").push_bind(v);
    }
    qb.push(" WHERE id = ").push_bind(id);
    qb.build().execute(&st.db).await?;
    let row: MediaRow = sqlx::query_as(&format!("{MEDIA_SELECT} WHERE m.id = $1")).bind(id).fetch_one(&st.db).await?;
    media_out(st, b, user(&ctx)?, vec![row])
        .await?
        .pop()
        .ok_or_else(|| ApiError::not_found(noct_core::tr!("media.not_found")))
}

/// Outcome of a guarded delete for one requested id.
enum Deletion {
    Deleted,
    NotFound,
    InUse(Vec<Usage>),
}

/// Deletes the images of the blog that nothing references. Check, delete and audit entry share
/// one transaction that blocks writes on the searched tables. The storage objects are removed
/// after the commit. Residual risk: an editor that already holds the URL can still save it after
/// the commit.
async fn delete_unused(ctx: &RouteCtx, ids: &[Uuid]) -> Result<Vec<(Uuid, Deletion)>, ApiError> {
    let st = &ctx.state;
    let b = blog(ctx)?;
    let uid = user(ctx)?;
    let mut tx = st.db.begin().await?;
    usage::lock_sources(&mut tx).await?;
    let rows: Vec<(Uuid, String, Option<String>)> =
        sqlx::query_as("SELECT id, url, object_key FROM media_files WHERE blog_id = $1 AND id = ANY($2) FOR UPDATE")
            .bind(b.id)
            .bind(ids)
            .fetch_all(&mut *tx)
            .await?;
    let needles: Vec<String> = rows.iter().map(|(_, url, key)| usage::needle(url, key.as_deref())).collect();
    let found = usage::find(&mut tx, &needles).await?;
    let mut outcome: HashMap<Uuid, Deletion> = HashMap::new();
    let mut deleted = Vec::new();
    let mut keys = Vec::new();
    for ((id, url, key), used) in rows.into_iter().zip(found) {
        if used.is_empty() {
            deleted.push(json!({"id": id, "url": url}));
            keys.extend(key);
            outcome.insert(id, Deletion::Deleted);
        } else {
            outcome.insert(id, Deletion::InUse(used));
        }
    }
    if !deleted.is_empty() {
        let gone: Vec<Uuid> =
            outcome.iter().filter(|(_, d)| matches!(d, Deletion::Deleted)).map(|(id, _)| *id).collect();
        sqlx::query("DELETE FROM media_files WHERE id = ANY($1)").bind(&gone).execute(&mut *tx).await?;
        let actor = noct_audit::user_actor(&mut tx, uid).await.map_err(ApiError::internal)?;
        noct_audit::record(
            &mut tx,
            Entry {
                action: "media.deleted",
                actor,
                target: Some(("blog", b.id)),
                blog_id: Some(b.id),
                meta: &ctx.meta,
                payload: json!({ "media": deleted }),
            },
        )
        .await
        .map_err(ApiError::internal)?;
    }
    tx.commit().await?;

    let bucket = &st.config.storage.bucket_content;
    for key in keys {
        for k in std::iter::once(key.clone()).chain(variants::variant_keys(&key)) {
            if let Err(e) = st.services.storage.delete(bucket, &k).await {
                // The row is already gone: an orphan object must not make the request fail
                tracing::warn!(error = %e, key = k, "cancellazione dell'oggetto su storage non riuscita");
            }
        }
    }
    Ok(ids.iter().map(|id| (*id, outcome.remove(id).unwrap_or(Deletion::NotFound))).collect())
}

/// 409 message for an image that is still referenced.
fn in_use_error(blog: Uuid, used: &[Usage]) -> ApiError {
    if used.iter().any(|u| u.kind == "blog_cover" && u.blog_id == Some(blog)) {
        return ApiError::conflict(noct_core::tr!("media.in_use_cover"));
    }
    if used.iter().any(|u| matches!(u.kind, "post" | "post_cover")) {
        return ApiError::conflict(noct_core::tr!("media.in_use_post"));
    }
    let mut kinds: Vec<&str> = used.iter().map(|u| u.kind).collect();
    kinds.dedup();
    ApiError::conflict(noct_core::tr!("media.in_use_kinds", kinds = kinds.join(", ")))
}

pub async fn delete_media(ctx: RouteCtx) -> Result<(), ApiError> {
    let id = parse_uuid(ctx.path.get("media_id").map(String::as_str).unwrap_or_default())?;
    match delete_unused(&ctx, &[id]).await?.pop() {
        Some((_, Deletion::Deleted)) => Ok(()),
        Some((_, Deletion::InUse(used))) => Err(in_use_error(blog(&ctx)?.id, &used)),
        _ => Err(ApiError::not_found(noct_core::tr!("media.not_found"))),
    }
}

/// Largest number of ids accepted by one bulk delete.
const MAX_BULK_DELETE: usize = 100;

pub async fn delete_unused_media(ctx: RouteCtx, body: MediaBulkDelete) -> Result<MediaBulkDeleteOut, ApiError> {
    let mut seen = HashSet::new();
    let mut ids = Vec::new();
    for raw in &body.ids {
        let id = parse_uuid(raw)?;
        if seen.insert(id) {
            ids.push(id);
        }
    }
    if ids.is_empty() || ids.len() > MAX_BULK_DELETE {
        return Err(ApiError::bad_request(noct_core::tr!("media.bulk_delete_range", max = MAX_BULK_DELETE)));
    }
    let outcomes = delete_unused(&ctx, &ids).await?;
    let links = Permalinks::load(&ctx.state).await?;
    let visible = my_blogs(&ctx.state, user(&ctx)?).await?;
    let mut deleted = Vec::new();
    let mut blocked = Vec::new();
    for (id, outcome) in outcomes {
        match outcome {
            Deletion::Deleted => deleted.push(json!(id)),
            Deletion::NotFound => blocked.push(json!({"id": id, "reason": "not_found", "used_in": []})),
            Deletion::InUse(used) => {
                let used_in: Vec<Value> = used.iter().map(|u| u.to_json(&links, &visible)).collect();
                blocked.push(json!({"id": id, "reason": "in_use", "used_in": used_in}));
            }
        }
    }
    Ok(MediaBulkDeleteOut { deleted: Value::Array(deleted), blocked: Value::Array(blocked) })
}

// ---- cover and favicon ----------------------------------------------------------------------------------

/// Accepted formats for the cover (column `cover_image_format`).
const COVER_FORMATS: &[&str] = &["panoramic", "standard", "tall"];

async fn images_response(ctx: &RouteCtx) -> Result<Value, ApiError> {
    let b = blog(ctx)?;
    ctx.state.services.revalidate.spawn(vec![revalidate::blog(&b.slug)]);
    noct_blogs::view::render_one(&ctx.state, b.id, Some(user(ctx)?)).await
}

pub async fn upload_cover(ctx: RouteCtx) -> Result<Value, ApiError> {
    let st = &ctx.state;
    let b = owner_only(&ctx)?;
    let (up, keep_original) = read_content_upload(&ctx).await?;
    let stored = store_content_image(st, b, &up, keep_original).await?;
    // Like any other image, the cover also enters the library
    insert_media(st, b.id, user(&ctx)?, &stored).await?;
    sqlx::query(
        "UPDATE blogs SET cover_image_url = $2, cover_image_is_sensitive = $3, cover_image_categories = '{}',
                cover_image_alt_text = '', cover_image_focus_y = 50, updated_at = now() WHERE id = $1",
    )
    .bind(b.id)
    .bind(&stored.url)
    .bind(stored.is_sensitive)
    .execute(&st.db)
    .await?;
    images_response(&ctx).await
}

pub async fn update_cover(ctx: RouteCtx, body: CoverImageUpdate) -> Result<Value, ApiError> {
    let st = &ctx.state;
    let b = owner_only(&ctx)?;
    let has_cover: bool = sqlx::query_scalar("SELECT cover_image_url IS NOT NULL FROM blogs WHERE id = $1")
        .bind(b.id)
        .fetch_one(&st.db)
        .await?;
    if !has_cover {
        return Err(ApiError::bad_request(noct_core::tr!("media.no_cover")));
    }
    // Each field is read from the raw body: absent = unchanged, null or invalid value = 400
    let raw = body_map(&ctx.body);
    let format = match raw.get("format") {
        None => None,
        Some(v) => Some(
            v.as_str()
                .filter(|f| COVER_FORMATS.contains(f))
                .ok_or_else(|| ApiError::bad_request(noct_core::tr!("media.cover_format_invalid")))?,
        ),
    };
    let focus_y = match raw.get("focus_y") {
        None => None,
        Some(v) => Some(
            v.as_i64()
                .filter(|n| (0..=100).contains(n))
                .ok_or_else(|| ApiError::bad_request(noct_core::tr!("media.focus_invalid")))?,
        ),
    };
    let categories = match &body.categories {
        Some(c) => Some(validate_categories(c).map_err(ApiError::bad_request)?),
        None => None,
    };
    let mut qb = QueryBuilder::<Postgres>::new("UPDATE blogs SET updated_at = now()");
    // The categories determine the notice: they are touched together, and only if the body contains them
    if let Some(categories) = categories {
        qb.push(", cover_image_is_sensitive = ").push_bind(!categories.is_empty());
        qb.push(", cover_image_categories = ").push_bind(categories);
    }
    if let Some(format) = format {
        qb.push(", cover_image_format = ").push_bind(format);
    }
    if let Some(focus_y) = focus_y {
        // The 0..=100 range is already validated above, so the conversion into i32 always succeeds
        qb.push(", cover_image_focus_y = ").push_bind(i32::try_from(focus_y).map_err(ApiError::internal)?);
    }
    if raw.contains_key("alt_text") {
        qb.push(", cover_image_alt_text = ").push_bind(body.alt_text.clone().unwrap_or_default());
    }
    qb.push(" WHERE id = ").push_bind(b.id);
    qb.build().execute(&st.db).await?;
    images_response(&ctx).await
}

pub async fn delete_cover(ctx: RouteCtx) -> Result<Value, ApiError> {
    let b = owner_only(&ctx)?;
    // The object on storage stays: it may be cited elsewhere; the format stays, the focus returns to the center
    sqlx::query(
        "UPDATE blogs SET cover_image_url = NULL, cover_image_is_sensitive = false, cover_image_categories = '{}',
                cover_image_alt_text = '', cover_image_focus_y = 50, updated_at = now() WHERE id = $1",
    )
    .bind(b.id)
    .execute(&ctx.state.db)
    .await?;
    images_response(&ctx).await
}

pub async fn upload_favicon(ctx: RouteCtx) -> Result<Value, ApiError> {
    let st = &ctx.state;
    let b = owner_only(&ctx)?;
    let (up, keep_metadata) = read_identity_upload(&ctx).await?;
    let ext = upload::check_image(&up, FAVICON_TYPES, MAX_FAVICON_BYTES, "PNG, JPEG o WEBP", "512 KiB")?;
    let up = up.cleaned(keep_metadata);
    let key = upload::favicon_key(b.id, ext);
    let bucket = &st.config.storage.bucket_avatars;
    st.services.storage.put(bucket, &key, up.data.clone(), &up.content_type).await.map_err(ApiError::internal)?;
    let old: Option<String> =
        sqlx::query_scalar("SELECT favicon_object_key FROM blogs WHERE id = $1").bind(b.id).fetch_one(&st.db).await?;
    sqlx::query("UPDATE blogs SET favicon_object_key = $2, updated_at = now() WHERE id = $1")
        .bind(b.id)
        .bind(&key)
        .execute(&st.db)
        .await?;
    // The favicon is small and dedicated: the previous one is deleted (unlike the cover)
    if let Some(old) = old
        && let Err(e) = st.services.storage.delete(bucket, &old).await
    {
        tracing::warn!(error = %e, old, "cancellazione della favicon precedente non riuscita");
    }
    images_response(&ctx).await
}

pub async fn delete_favicon(ctx: RouteCtx) -> Result<Value, ApiError> {
    let st = &ctx.state;
    let b = owner_only(&ctx)?;
    let old: Option<String> =
        sqlx::query_scalar("SELECT favicon_object_key FROM blogs WHERE id = $1").bind(b.id).fetch_one(&st.db).await?;
    if let Some(old) = old {
        sqlx::query("UPDATE blogs SET favicon_object_key = NULL, updated_at = now() WHERE id = $1")
            .bind(b.id)
            .execute(&st.db)
            .await?;
        if let Err(e) = st.services.storage.delete(&st.config.storage.bucket_avatars, &old).await {
            tracing::warn!(error = %e, old, "cancellazione della favicon non riuscita");
        }
    }
    images_response(&ctx).await
}

/// Library of all the blogs of the user (owner or collaborator, excluding those in
/// deletion), with the owning blog and all the references to each image.
pub async fn my_media(ctx: RouteCtx) -> Result<Vec<Value>, ApiError> {
    let st = &ctx.state;
    let uid = user(&ctx)?;
    #[derive(FromRow)]
    struct BlogOfMedia {
        id: Uuid,
        slug: String,
        title: String,
    }
    let blogs: Vec<BlogOfMedia> = sqlx::query_as(
        "SELECT b.id, b.slug, b.title FROM blogs b WHERE b.deleted_at IS NULL AND (b.owner_id = $1 OR EXISTS
             (SELECT 1 FROM blog_memberships mb WHERE mb.blog_id = b.id AND mb.user_id = $1))",
    )
    .bind(uid)
    .fetch_all(&st.db)
    .await?;
    let ids: Vec<Uuid> = blogs.iter().map(|b| b.id).collect();
    #[derive(FromRow)]
    struct Row {
        #[sqlx(flatten)]
        media: MediaRow,
        blog_id: Uuid,
    }
    let select = MEDIA_SELECT.replacen("SELECT ", "SELECT m.blog_id, ", 1);
    let rows: Vec<Row> =
        sqlx::query_as(&format!("{select} WHERE m.blog_id = ANY($1) ORDER BY m.created_at DESC, m.id"))
            .bind(&ids)
            .fetch_all(&st.db)
            .await?;
    let (media, owners): (Vec<MediaRow>, Vec<Uuid>) = rows.into_iter().map(|r| (r.media, r.blog_id)).unzip();
    Ok(with_usages(st, uid, &media)
        .await?
        .into_iter()
        .zip(owners)
        .map(|((mut item, _), owner)| {
            if let Some(b) = blogs.iter().find(|b| b.id == owner) {
                item["blog_slug"] = json!(b.slug);
                item["blog_title"] = json!(b.title);
            }
            item
        })
        .collect())
}

pub use crate::private::get_private_media;
