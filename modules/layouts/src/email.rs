//! Email rendering of the `newsletter` layout: the frame around the body of every campaign of a
//! Space (or of the platform digest).
//!
//! Only the block types of [`crate::model::EMAIL_TYPES`]: one column, inline styles, tables for the
//! button and the post list (email clients ignore `<style>` and most CSS layout). Every block has a
//! plaintext twin, for the `text/plain` part of the message. The footer with the unsubscribe link
//! is not part of the layout: the newsletter module always adds it.

use noct_core::{
    ApiError, AppState,
    markdown::{render_safe_html, snippet::strip_tags},
    permalink::{Permalinks, absolute_url},
};
use serde_json::Value;
use uuid::Uuid;

/// The Space of the email (`None`: the platform digest).
#[derive(Debug, Clone, Copy)]
pub struct Space<'a> {
    pub id: Uuid,
    pub slug: &'a str,
}

/// The rendered body of the campaign, which the `content` block places in the frame.
pub struct Body<'a> {
    pub html: &'a str,
    pub text: &'a str,
}

/// HTML and plaintext of a sample campaign body, for the preview of the builder.
pub const SAMPLE_HTML: &str = "<h3>Titolo della campagna</h3><p>Qui compare il testo della campagna o \
     l'annuncio del nuovo articolo, con il link per leggerlo.</p>";
pub const SAMPLE_TEXT: &str = "Titolo della campagna\n\nQui compare il testo della campagna o l'annuncio del \
     nuovo articolo, con il link per leggerlo.";

/// The saved `newsletter` layout of a Space or of the platform, when the module is on.
pub async fn saved(st: &AppState, blog: Option<Uuid>) -> Result<Option<Value>, sqlx::Error> {
    if !st.module_enabled("layouts") {
        return Ok(None);
    }
    match blog {
        Some(b) => {
            sqlx::query_scalar("SELECT layout FROM space_layouts WHERE blog_id = $1 AND page = 'newsletter'")
                .bind(b)
                .fetch_optional(&st.db)
                .await
        }
        None => {
            sqlx::query_scalar("SELECT layout FROM platform_layouts WHERE page = 'newsletter'")
                .fetch_optional(&st.db)
                .await
        }
    }
}

pub fn escape(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;").replace('\'', "&#x27;")
}

/// An absolute address for a link of a block: a path (`/...`) becomes a URL of the platform, or of
/// the Space's own domain when it is a path of the Space.
async fn absolute(st: &AppState, space: Option<Space<'_>>, url: &str) -> String {
    if !url.starts_with('/') {
        return url.to_string();
    }
    if let Some(s) = space {
        let prefix = format!("/{}", s.slug);
        if url == prefix || url.starts_with(&format!("{prefix}/")) || url.starts_with(&format!("{prefix}?")) {
            return absolute_url(st, s.slug, url).await;
        }
    }
    format!("https://{}{url}", st.config.instance_fqdn)
}

const H2: &str = "font-size:20px;line-height:1.3;margin:24px 0 12px;color:#111;";

fn heading(block: &Value, html: &mut String, text: &mut String) {
    if let Some(t) = block["title"].as_str() {
        html.push_str(&format!("<h2 style=\"{H2}\">{}</h2>", escape(t)));
        text.push_str(&format!("{}\n{}\n\n", t.to_uppercase(), "=".repeat(t.chars().count().min(60))));
    }
}

/// Markdown of a `text` block: HTML and plaintext, with the `[[noct:...]]` tags expanded when the
/// `snippets` module is on (removed otherwise).
async fn markdown(st: &AppState, space: Option<Space<'_>>, md: &str) -> Result<(String, String), ApiError> {
    if st.module_enabled("snippets") {
        let doc = noct_snippets::engine::Doc { blog_id: space.map(|s| s.id), post_id: None };
        return noct_snippets::expand::render_document(st, &doc, md).await;
    }
    let md = strip_tags(md);
    Ok((render_safe_html(&md), md))
}

const EXCERPT: usize = 180;

fn excerpt(content: &str) -> String {
    let text = strip_tags(content).split_whitespace().collect::<Vec<_>>().join(" ");
    if text.chars().count() <= EXCERPT {
        return text;
    }
    let cut: String = text.chars().take(EXCERPT).collect();
    let cut = cut.rsplit_once(' ').map(|(head, _)| head).unwrap_or(&cut);
    format!("{cut}…")
}

/// Latest published articles of the Space (or of the public Spaces, for the platform), with the
/// fixed filters of the block. Posts with a password give no excerpt and are left out.
async fn latest(
    st: &AppState,
    space: Option<Space<'_>>,
    block: &Value,
) -> Result<Vec<(String, String, String)>, ApiError> {
    let limit = block["limit"].as_i64().unwrap_or(10).clamp(1, 50);
    let category = if st.module_enabled("taxonomy") { block["category"].as_str() } else { None };
    let category_clause = if category.is_some() {
        "AND EXISTS (SELECT 1 FROM post_categories pc JOIN categories c ON c.id = pc.category_id
                     WHERE pc.post_id = p.id AND c.slug = $4)"
    } else {
        "AND $4::text IS NULL"
    };
    let sql = format!(
        "SELECT p.title, p.slug, b.slug, p.content FROM posts p JOIN blogs b ON b.id = p.blog_id
         WHERE p.status = 'published' AND NOT p.is_hidden AND p.password_hash IS NULL
           AND p.content_kind = 'article'
           AND b.deleted_at IS NULL AND NOT b.is_suspended AND NOT b.is_paused
           AND (($1::uuid IS NULL AND b.visibility = 'public') OR p.blog_id = $1)
           AND ($2::text IS NULL OR EXISTS (SELECT 1 FROM post_tags pt JOIN tags t ON t.id = pt.tag_id
                                            WHERE pt.post_id = p.id AND lower(t.name) = lower($2)))
           AND ($3::text IS NULL OR p.locale = $3)
           {category_clause}
         ORDER BY p.published_at DESC NULLS LAST LIMIT $5"
    );
    let rows: Vec<(String, String, String, String)> = sqlx::query_as(&sql)
        .bind(space.map(|s| s.id))
        .bind(block["tag"].as_str())
        .bind(block["locale"].as_str())
        .bind(category)
        .bind(limit)
        .fetch_all(&st.db)
        .await?;
    let links = Permalinks::load(st).await?;
    let mut out = Vec::with_capacity(rows.len());
    for (title, slug, blog, content) in rows {
        let url = absolute_url(st, &blog, &links.of(&blog, &slug)).await;
        out.push((title, url, excerpt(&content)));
    }
    Ok(out)
}

/// The frame rendered around `body`: HTML (a fragment for the `<body>` of the message) and
/// plaintext. Blocks of a type unknown here (a newer layout) are skipped.
pub async fn render(
    st: &AppState,
    space: Option<Space<'_>>,
    layout: &Value,
    body: Body<'_>,
) -> Result<(String, String), ApiError> {
    let mut html = String::new();
    let mut text = String::new();
    for block in layout["main"].as_array().into_iter().flatten() {
        match block["type"].as_str().unwrap_or_default() {
            "content" => {
                html.push_str(body.html);
                text.push_str(body.text.trim_end());
                text.push_str("\n\n");
            }
            "text" => {
                heading(block, &mut html, &mut text);
                let (h, t) = markdown(st, space, block["markdown"].as_str().unwrap_or_default()).await?;
                html.push_str(&h);
                text.push_str(t.trim_end());
                text.push_str("\n\n");
            }
            "image" => {
                let Some(url) = block["url"].as_str() else { continue };
                let src = absolute(st, space, url).await;
                let alt = block["alt"].as_str().unwrap_or_default();
                let mut img = format!(
                    "<img src=\"{}\" alt=\"{}\" width=\"600\" style=\"max-width:100%;height:auto;display:block;border:0;\">",
                    escape(&src),
                    escape(alt)
                );
                if let Some(link) = block["link"].as_str() {
                    let href = absolute(st, space, link).await;
                    img = format!("<a href=\"{}\">{img}</a>", escape(&href));
                    text.push_str(&format!("[{alt}] {href}\n"));
                } else if !alt.is_empty() {
                    text.push_str(&format!("[{alt}]\n"));
                }
                html.push_str(&format!("<div style=\"margin:16px 0;\">{img}"));
                if let Some(c) = block["caption"].as_str() {
                    html.push_str(&format!(
                        "<p style=\"font-size:13px;color:#666;text-align:center;margin:6px 0 0;\">{}</p>",
                        escape(c)
                    ));
                    text.push_str(&format!("{c}\n"));
                }
                html.push_str("</div>");
                text.push('\n');
            }
            "button" => {
                let (Some(label), Some(url)) = (block["label"].as_str(), block["url"].as_str()) else { continue };
                let href = absolute(st, space, url).await;
                let (bg, fg, border) = if block["style"] == "secondary" {
                    ("#ffffff", "#111111", "#cccccc")
                } else {
                    ("#111111", "#ffffff", "#111111")
                };
                html.push_str(&format!(
                    "<table role=\"presentation\" cellspacing=\"0\" cellpadding=\"0\" border=\"0\" style=\"margin:16px 0;\"><tr>\
                     <td style=\"background:{bg};border:1px solid {border};border-radius:6px;\">\
                     <a href=\"{}\" style=\"display:inline-block;padding:10px 20px;color:{fg};text-decoration:none;font-weight:600;\">{}</a>\
                     </td></tr></table>",
                    escape(&href),
                    escape(label)
                ));
                text.push_str(&format!("{label}: {href}\n\n"));
            }
            "divider" => {
                html.push_str("<hr style=\"border:none;border-top:1px solid #ddd;margin:24px 0;\">");
                text.push_str("---\n\n");
            }
            "posts" => {
                let posts = latest(st, space, block).await?;
                if posts.is_empty() {
                    continue;
                }
                heading(block, &mut html, &mut text);
                html.push_str(
                    "<table role=\"presentation\" width=\"100%\" cellspacing=\"0\" cellpadding=\"0\" border=\"0\">",
                );
                for (title, url, ex) in &posts {
                    html.push_str(&format!(
                        "<tr><td style=\"padding:10px 0;border-bottom:1px solid #eee;\">\
                         <a href=\"{}\" style=\"color:#111;font-weight:600;text-decoration:none;\">{}</a>",
                        escape(url),
                        escape(title)
                    ));
                    if !ex.is_empty() {
                        html.push_str(&format!("<br><span style=\"font-size:14px;color:#555;\">{}</span>", escape(ex)));
                    }
                    html.push_str("</td></tr>");
                    text.push_str(&format!("- {title}\n  {url}\n"));
                }
                html.push_str("</table>");
                text.push('\n');
            }
            _ => {}
        }
    }
    Ok((html, text.trim_end().to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn excerpt_strips_tags_and_cuts_at_a_word() {
        assert_eq!(excerpt("uno  [[noct:x]] due"), "uno due");
        let long = "parola ".repeat(100);
        let e = excerpt(&long);
        assert!(e.ends_with('…') && e.chars().count() <= EXCERPT + 1, "{e}");
    }

    #[test]
    fn escapes_markup() {
        assert_eq!(escape("<a href=\"x\">&'"), "&lt;a href=&quot;x&quot;&gt;&amp;&#x27;");
    }
}
