//! Where a library image is referenced. The search runs at read time over every table that holds
//! Markdown or URLs: there is no usage table to keep in sync.
//!
//! Excluded on purpose: caches and logs (`link_preview_cache`, `noct_outbox`, `audit_log`),
//! because they are not content and would keep an image locked forever.

use crate::variants;
use noct_core::{ApiError, permalink::Permalinks};
use serde_json::{Value, json};
use sqlx::{FromRow, PgConnection};
use std::collections::{HashMap, HashSet};
use uuid::Uuid;

/// One place to search. `sql` returns `ref, blog_id, title, post_id, post_slug, path, hay`:
/// `hay` is the searched text and `path` is the link used when there is no post (a path inside
/// the blog space if `blog_id` is set, otherwise a site path).
struct Source {
    kind: &'static str,
    /// Tables read by `sql`. The first one may belong to a module that was never activated.
    tables: &'static [&'static str],
    sql: &'static str,
}

/// The order is the order of the usage list. `posts` stays first: it is also the lock order.
const SOURCES: &[Source] = &[
    Source {
        kind: "post",
        tables: &["posts"],
        sql: "SELECT id::text AS ref, blog_id, title::text AS title, id AS post_id, slug::text AS post_slug,
                     '' AS path, content AS hay FROM posts",
    },
    Source {
        kind: "post",
        tables: &["post_media", "posts"],
        sql: "SELECT p.id::text AS ref, p.blog_id, p.title::text AS title, p.id AS post_id, p.slug::text AS post_slug,
                     '' AS path, m.url AS hay FROM post_media m JOIN posts p ON p.id = m.post_id",
    },
    Source {
        kind: "post_cover",
        tables: &["posts"],
        sql: "SELECT id::text AS ref, blog_id, title::text AS title, id AS post_id, slug::text AS post_slug,
                     '' AS path, cover_image_url::text AS hay FROM posts",
    },
    Source {
        kind: "revision",
        tables: &["post_revisions", "posts"],
        sql: "SELECT p.id::text AS ref, p.blog_id, p.title::text AS title, p.id AS post_id, p.slug::text AS post_slug,
                     '' AS path, r.content AS hay FROM post_revisions r JOIN posts p ON p.id = r.post_id",
    },
    Source {
        kind: "blog_cover",
        tables: &["blogs"],
        sql: "SELECT id::text AS ref, id AS blog_id, title::text AS title, NULL::uuid AS post_id,
                     NULL::text AS post_slug, '' AS path, cover_image_url::text AS hay FROM blogs",
    },
    Source {
        kind: "blog",
        tables: &["blogs"],
        sql: "SELECT id::text AS ref, id AS blog_id, title::text AS title, NULL::uuid AS post_id,
                     NULL::text AS post_slug, '' AS path, concat_ws(' ', subtitle, description) AS hay FROM blogs",
    },
    Source {
        kind: "blog_config",
        tables: &["blog_configs", "blogs"],
        sql: "SELECT b.id::text AS ref, b.id AS blog_id, b.title::text AS title, NULL::uuid AS post_id,
                     NULL::text AS post_slug, '' AS path, c.config::text AS hay
              FROM blog_configs c JOIN blogs b ON b.id = c.blog_id",
    },
    Source {
        kind: "page",
        tables: &["blog_pages"],
        sql: "SELECT id::text AS ref, blog_id, title::text AS title, NULL::uuid AS post_id, NULL::text AS post_slug,
                     '/pagina/' || slug AS path, content AS hay FROM blog_pages",
    },
    Source {
        kind: "page",
        tables: &["platform_pages"],
        // the title of an unpublished site page is not shown
        sql: "SELECT id::text AS ref, NULL::uuid AS blog_id,
                     CASE WHEN is_published THEN title::text END AS title, NULL::uuid AS post_id,
                     NULL::text AS post_slug, '/p/' || slug AS path, content AS hay FROM platform_pages",
    },
    Source {
        kind: "publication",
        tables: &["publications"],
        sql: "SELECT id::text AS ref, blog_id, title::text AS title, NULL::uuid AS post_id, NULL::text AS post_slug,
                     '/pub/' || name AS path, concat_ws(' ', title, description) AS hay FROM publications",
    },
    Source {
        kind: "note",
        tables: &["blog_notes"],
        sql: "SELECT id::text AS ref, blog_id, title, NULL::uuid AS post_id, NULL::text AS post_slug,
                     '/bibliografia' AS path, concat_ws(' ', content, url, source) AS hay FROM blog_notes",
    },
    Source {
        kind: "note",
        tables: &["post_notes", "posts"],
        sql: "SELECT p.id::text AS ref, p.blog_id, p.title::text AS title, p.id AS post_id, p.slug::text AS post_slug,
                     '' AS path, concat_ws(' ', n.content, n.url, n.source) AS hay
              FROM post_notes n JOIN posts p ON p.id = n.post_id",
    },
    Source {
        kind: "comment",
        tables: &["comments", "posts"],
        sql: "SELECT c.id::text AS ref, p.blog_id, p.title::text AS title, p.id AS post_id, p.slug::text AS post_slug,
                     '' AS path, c.content AS hay
              FROM comments c JOIN posts p ON p.id = c.post_id WHERE c.status::text <> 'rejected'",
    },
    Source {
        kind: "sandbox",
        tables: &["sandbox_notes"],
        sql: "SELECT id::text AS ref, blog_id, title::text AS title, NULL::uuid AS post_id, NULL::text AS post_slug,
                     '' AS path, body AS hay FROM sandbox_notes",
    },
    Source {
        kind: "newsletter",
        tables: &["newsletter_campaigns"],
        // the subject of a site campaign is not shown
        sql: "SELECT id::text AS ref, blog_id, CASE WHEN blog_id IS NOT NULL THEN subject::text END AS title,
                     NULL::uuid AS post_id, NULL::text AS post_slug,
                     CASE WHEN blog_id IS NULL THEN '/admin/newsletter' ELSE '/dashboard' END AS path,
                     body_markdown AS hay FROM newsletter_campaigns",
    },
    Source {
        kind: "newsletter",
        tables: &["newsletter_blog_settings"],
        sql: "SELECT blog_id::text AS ref, blog_id, NULL::text AS title, NULL::uuid AS post_id,
                     NULL::text AS post_slug, '/dashboard' AS path, banner_url::text AS hay
              FROM newsletter_blog_settings",
    },
    Source {
        kind: "newsletter",
        tables: &["newsletter_platform_settings"],
        sql: "SELECT 'platform' AS ref, NULL::uuid AS blog_id, NULL::text AS title, NULL::uuid AS post_id,
                     NULL::text AS post_slug, '/admin/newsletter' AS path, banner_url::text AS hay
              FROM newsletter_platform_settings",
    },
    Source {
        kind: "branding",
        tables: &["site_branding"],
        sql: "SELECT id::text AS ref, NULL::uuid AS blog_id, site_name::text AS title, NULL::uuid AS post_id,
                     NULL::text AS post_slug, '/admin/seo' AS path,
                     concat_ws(' ', icon_key, social_image_key, extra_meta::text) AS hay FROM site_branding",
    },
    Source {
        kind: "legal",
        tables: &["legal_documents"],
        sql: "SELECT id::text AS ref, NULL::uuid AS blog_id, title::text AS title, NULL::uuid AS post_id,
                     NULL::text AS post_slug, '/admin/legale/' || doc || '/' || locale AS path, content AS hay
              FROM legal_documents",
    },
    Source {
        kind: "site_text",
        tables: &["platform_config"],
        sql: "SELECT 'footer' AS ref, NULL::uuid AS blog_id, NULL::text AS title, NULL::uuid AS post_id,
                     NULL::text AS post_slug, '/admin/impostazioni' AS path,
                     concat_ws(' ', footer_column1_markdown, footer_column2_markdown, footer_column3_markdown,
                               footer_bottom_bar_markdown) AS hay FROM platform_config",
    },
    Source {
        kind: "site_text",
        tables: &["site_texts"],
        sql: "SELECT locale || ':' || key AS ref, NULL::uuid AS blog_id, key::text AS title, NULL::uuid AS post_id,
                     NULL::text AS post_slug, '/admin/testi' AS path, value AS hay FROM site_texts",
    },
    Source {
        kind: "avatar",
        tables: &["users"],
        sql: "SELECT id::text AS ref, NULL::uuid AS blog_id, username::text AS title, NULL::uuid AS post_id,
                     NULL::text AS post_slug, '/u/' || username AS path, avatar_object_key::text AS hay FROM users",
    },
    Source {
        kind: "profile",
        tables: &["users"],
        sql: "SELECT id::text AS ref, NULL::uuid AS blog_id, username::text AS title, NULL::uuid AS post_id,
                     NULL::text AS post_slug, '/u/' || username AS path, bio AS hay FROM users",
    },
    Source {
        kind: "profile",
        tables: &["social_links", "users"],
        sql: "SELECT u.id::text AS ref, NULL::uuid AS blog_id, u.username::text AS title, NULL::uuid AS post_id,
                     NULL::text AS post_slug, '/u/' || u.username AS path, l.url::text AS hay
              FROM social_links l JOIN users u ON u.id = l.user_id",
    },
];

/// The text that identifies an image. For an uploaded file it is the object key, which holds a
/// UUID: it matches absolute and relative URLs. If the file has WebP variants the extension is
/// dropped, so that the variant URLs match too. Imported images only have their URL.
pub fn needle(url: &str, object_key: Option<&str>) -> String {
    match object_key {
        Some(key) if !variants::variant_keys(key).is_empty() => {
            key.rsplit_once('.').map_or(key, |(stem, _)| stem).to_string()
        }
        Some(key) => key.to_string(),
        None => url.to_string(),
    }
}

#[derive(FromRow)]
struct Hit {
    needle_index: i64,
    r#ref: String,
    blog_id: Option<Uuid>,
    blog_slug: Option<String>,
    title: Option<String>,
    post_id: Option<Uuid>,
    post_slug: Option<String>,
    path: String,
}

#[derive(Debug, Clone)]
pub struct Usage {
    pub kind: &'static str,
    pub blog_id: Option<Uuid>,
    blog_slug: Option<String>,
    title: Option<String>,
    pub post_id: Option<Uuid>,
    post_slug: Option<String>,
    path: String,
}

impl Usage {
    /// API form. `visible` lists the blogs of the viewer: a reference that lives in any other
    /// blog is reported without titles and links, which could disclose private drafts.
    pub fn to_json(&self, links: &Permalinks, visible: &HashSet<Uuid>) -> Value {
        if self.blog_id.is_some_and(|b| !visible.contains(&b)) {
            return json!({
                "kind": self.kind, "title": null, "link": null,
                "post_id": null, "post_slug": null, "post_title": null, "permalink": null,
            });
        }
        let permalink = match (&self.blog_slug, &self.post_slug) {
            (Some(blog), Some(post)) => Some(links.of(blog, post)),
            _ => None,
        };
        let link = permalink.clone().or_else(|| match &self.blog_slug {
            Some(blog) if self.path == "/dashboard" => Some(format!("/dashboard/blogs/{blog}")),
            Some(blog) => Some(links.space(blog, &self.path)),
            None => Some(self.path.clone()),
        });
        json!({
            "kind": self.kind, "title": self.title, "link": link,
            "post_id": self.post_id, "post_slug": self.post_slug,
            "post_title": self.post_id.and(self.title.as_ref()), "permalink": permalink,
        })
    }
}

/// Sources whose table exists in this database.
async fn available(conn: &mut PgConnection) -> Result<Vec<&'static Source>, ApiError> {
    let names: Vec<&str> = SOURCES.iter().map(|s| s.tables[0]).collect();
    let present: Vec<String> =
        sqlx::query_scalar("SELECT t FROM unnest($1::text[]) AS t WHERE to_regclass(t) IS NOT NULL")
            .bind(names)
            .fetch_all(conn)
            .await?;
    Ok(SOURCES.iter().filter(|s| present.iter().any(|p| p == s.tables[0])).collect())
}

/// Blocks writes (not reads) on every searched table until the transaction ends, so that no new
/// reference can be saved between the check and the delete. Fails after a short wait.
pub async fn lock_sources(conn: &mut PgConnection) -> Result<(), ApiError> {
    let mut tables: Vec<&str> = Vec::new();
    for source in available(conn).await? {
        for table in source.tables {
            if !tables.contains(table) {
                tables.push(table);
            }
        }
    }
    sqlx::query("SET LOCAL lock_timeout = '5s'").execute(&mut *conn).await?;
    // the names are constants of this file
    for table in tables {
        sqlx::query(&format!("LOCK TABLE {table} IN SHARE MODE")).execute(&mut *conn).await.map_err(busy)?;
    }
    Ok(())
}

/// A lock wait over `lock_timeout` (SQLSTATE `55P03`) means a long write is in progress: the client
/// can retry, so `503` with `Retry-After` and code `media_busy`, not a server error.
fn busy(err: sqlx::Error) -> ApiError {
    if err.as_database_error().and_then(|e| e.code()).as_deref() == Some("55P03") {
        let mut e = ApiError::new(503, noct_core::tr!("media.busy")).with_code("media_busy");
        e.retry_after = Some(5);
        return e;
    }
    err.into()
}

/// Every reference to each needle, across all blogs. The result has one list per needle, in
/// the same order.
pub async fn find(conn: &mut PgConnection, needles: &[String]) -> Result<Vec<Vec<Usage>>, ApiError> {
    let mut out: Vec<Vec<Usage>> = vec![Vec::new(); needles.len()];
    if needles.is_empty() {
        return Ok(out);
    }
    let mut seen: HashMap<(usize, &str), HashSet<String>> = HashMap::new();
    for source in available(conn).await? {
        let hits: Vec<Hit> = sqlx::query_as(&format!(
            "SELECT n.i AS needle_index, s.ref, s.blog_id, b.slug::text AS blog_slug, s.title, s.post_id,
                    s.post_slug, s.path
             FROM ({}) s
             JOIN unnest($1::text[]) WITH ORDINALITY AS n(needle, i)
               ON n.needle <> '' AND strpos(s.hay, n.needle) > 0
             LEFT JOIN blogs b ON b.id = s.blog_id
             ORDER BY n.i, s.title, s.ref",
            source.sql
        ))
        .bind(needles)
        .fetch_all(&mut *conn)
        .await?;
        for hit in hits {
            let index = usize::try_from(hit.needle_index - 1).map_err(ApiError::internal)?;
            if !seen.entry((index, source.kind)).or_default().insert(hit.r#ref) {
                continue;
            }
            out[index].push(Usage {
                kind: source.kind,
                blog_id: hit.blog_id,
                blog_slug: hit.blog_slug,
                title: hit.title,
                post_id: hit.post_id,
                post_slug: hit.post_slug,
                path: hit.path,
            });
        }
    }
    Ok(out)
}

/// `(post, tag)` pairs: the tags of the library images (of `blog_ids`) that the posts `post_ids` use, in their
/// content, `post_media` or cover. Same matching rule as `find`. Used by the link map. Needs `media_files`.
pub async fn image_tags_by_post(
    db: &sqlx::PgPool,
    blog_ids: &[Uuid],
    post_ids: &[Uuid],
) -> Result<Vec<(Uuid, String)>, ApiError> {
    if blog_ids.is_empty() || post_ids.is_empty() {
        return Ok(Vec::new());
    }
    let images: Vec<(String, Option<String>, Vec<String>)> = sqlx::query_as(
        "SELECT url, object_key::text, tags FROM media_files WHERE blog_id = ANY($1) AND cardinality(tags) > 0",
    )
    .bind(blog_ids)
    .fetch_all(db)
    .await?;
    if images.is_empty() {
        return Ok(Vec::new());
    }
    let needles: Vec<String> = images.iter().map(|(url, key, _)| needle(url, key.as_deref())).collect();
    let has_post_media: bool = sqlx::query_scalar("SELECT to_regclass('post_media') IS NOT NULL").fetch_one(db).await?;
    let media_clause = if has_post_media {
        "OR EXISTS (SELECT 1 FROM post_media m WHERE m.post_id = p.id AND strpos(m.url, n.needle) > 0)"
    } else {
        ""
    };
    let hits: Vec<(i64, Uuid)> = sqlx::query_as(&format!(
        "SELECT n.i, p.id FROM unnest($2::text[]) WITH ORDINALITY AS n(needle, i)
         JOIN posts p ON p.id = ANY($1) AND n.needle <> ''
           AND (strpos(p.content, n.needle) > 0 OR strpos(coalesce(p.cover_image_url, ''), n.needle) > 0 {media_clause})"
    ))
    .bind(post_ids)
    .bind(&needles)
    .fetch_all(db)
    .await?;
    let mut out: Vec<(Uuid, String)> = Vec::new();
    let mut seen: HashSet<(Uuid, &str)> = HashSet::new();
    for (i, post) in hits {
        let Some((_, _, tags)) = usize::try_from(i - 1).ok().and_then(|i| images.get(i)) else { continue };
        for tag in tags {
            if seen.insert((post, tag.as_str())) {
                out.push((post, tag.clone()));
            }
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::needle;

    #[test]
    fn needle_covers_variants_and_falls_back_to_the_url() {
        assert_eq!(needle("u", Some("a/media/id-800x600.png")), "a/media/id-800x600");
        assert_eq!(needle("u", Some("a/media/id.gif")), "a/media/id.gif");
        assert_eq!(needle("https://example.com/1.png", None), "https://example.com/1.png");
    }
}
