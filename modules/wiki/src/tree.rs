//! The index of a Space is a tree of **translation groups**, not of single posts: the translations of a
//! page (`posts.translation_group_id`) share one node. `post_outline` keeps one row per post, so the git
//! export and the old data keep working, but every change is applied to the whole group: each
//! translation points to the translation of the parent in its own language (or, when that does not
//! exist, to the parent itself) and has the same position.

use noct_core::ApiError;
use serde_json::{Value, json};
use sqlx::PgConnection;
use std::collections::{HashMap, HashSet};
use uuid::Uuid;

/// A wiki page of the Space with its place in the tree.
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct Page {
    pub id: Uuid,
    pub group_id: Uuid,
    pub locale: String,
    pub parent_id: Option<Uuid>,
    pub position: Option<i32>,
}

/// All the wiki pages of the Space (articles are not in the tree), oldest first.
pub async fn pages(conn: &mut PgConnection, blog: Uuid) -> Result<Vec<Page>, ApiError> {
    Ok(sqlx::query_as(
        "SELECT p.id, p.translation_group_id AS group_id, p.locale, o.parent_id, o.position
         FROM posts p LEFT JOIN post_outline o ON o.post_id = p.id
         WHERE p.blog_id = $1 AND p.content_kind = 'wiki'
         ORDER BY p.created_at, p.id",
    )
    .bind(blog)
    .fetch_all(conn)
    .await?)
}

/// `post → group` of the pages.
pub fn group_of(pages: &[Page]) -> HashMap<Uuid, Uuid> {
    pages.iter().map(|p| (p.id, p.group_id)).collect()
}

/// The member of the group that carries its place: the original post when it has a row, otherwise the
/// first translation that has one, otherwise the original (or the oldest) post.
fn anchor<'a>(members: &[&'a Page]) -> Option<&'a Page> {
    let placed = |p: &&&Page| p.position.is_some();
    members
        .iter()
        .find(|p| p.id == p.group_id && p.position.is_some())
        .or_else(|| members.iter().find(placed))
        .or_else(|| members.iter().find(|p| p.id == p.group_id))
        .or_else(|| members.first())
        .copied()
}

/// `group → (parent group, position)`. A parent that is not a wiki page of the Space (deleted, converted
/// into an article) makes the group a root.
pub fn group_places(pages: &[Page]) -> HashMap<Uuid, (Option<Uuid>, Option<i32>)> {
    let groups = group_of(pages);
    let mut members: HashMap<Uuid, Vec<&Page>> = HashMap::new();
    for p in pages {
        members.entry(p.group_id).or_default().push(p);
    }
    members
        .into_iter()
        .map(|(group, list)| {
            let a = anchor(&list);
            let parent = a.and_then(|a| a.parent_id).and_then(|p| groups.get(&p).copied()).filter(|g| *g != group);
            (group, (parent, a.and_then(|a| a.position)))
        })
        .collect()
}

/// The translation of `group` in `locale`, if it exists.
pub fn member_in(pages: &[Page], group: Uuid, locale: &str) -> Option<Uuid> {
    pages.iter().find(|p| p.group_id == group && p.locale == locale).map(|p| p.id)
}

/// Places every translation of `group` under `parent` (a post of the parent group, or the root) at
/// `position`: each translation points to the parent in its own language when it exists.
pub async fn place_group(
    conn: &mut PgConnection,
    pages: &[Page],
    group: Uuid,
    parent: Option<Uuid>,
    position: i32,
) -> Result<(), ApiError> {
    let groups = group_of(pages);
    let parent_group = parent.and_then(|p| groups.get(&p).copied());
    let members: Vec<&Page> = pages.iter().filter(|p| p.group_id == group).collect();
    let ids: Vec<Uuid> = members.iter().map(|p| p.id).collect();
    let parents: Vec<Option<Uuid>> = members
        .iter()
        .map(|m| match parent_group {
            Some(g) => member_in(pages, g, &m.locale).or(parent),
            None => parent,
        })
        .collect();
    let positions = vec![position; ids.len()];
    sqlx::query(
        "INSERT INTO post_outline (post_id, parent_id, position) SELECT * FROM UNNEST($1::uuid[], $2::uuid[], $3::int[])
         ON CONFLICT (post_id) DO UPDATE SET parent_id = EXCLUDED.parent_id, position = EXCLUDED.position, updated_at = now()",
    )
    .bind(&ids)
    .bind(&parents)
    .bind(&positions)
    .execute(conn)
    .await?;
    Ok(())
}

/// `group → parent group` for [`crate::rules::check_parents`], with `group` moved under `parent`.
pub fn group_parent_map(pages: &[Page], moved: Option<(Uuid, Option<Uuid>)>) -> HashMap<Uuid, Option<Uuid>> {
    let mut map: HashMap<Uuid, Option<Uuid>> = group_places(pages).into_iter().map(|(g, (p, _))| (g, p)).collect();
    if let Some((group, parent)) = moved {
        map.insert(group, parent);
    }
    map
}

/// The groups of the Space, each once.
pub fn group_ids(pages: &[Page]) -> HashSet<Uuid> {
    pages.iter().map(|p| p.group_id).collect()
}

/// A page as shown in an index (current or of a version).
pub struct NodeRow {
    pub id: Uuid,
    pub group_id: Uuid,
    pub slug: String,
    pub title: String,
    pub locale: String,
    pub status: String,
    pub visible: bool,
}

/// The index in reading order (depth-first), one node per translation group. The node shows the
/// translation in `locale` when it exists, otherwise the one in `default_locale`, otherwise the original
/// (or the oldest); `translations` lists all the rows of the group. `rows` are oldest first; a group
/// whose parent is not among them moves up to the root.
pub fn nodes(
    rows: &[NodeRow],
    places: &HashMap<Uuid, (Option<Uuid>, Option<i32>)>,
    locale: Option<&str>,
    default_locale: &str,
) -> Vec<Value> {
    let mut order: Vec<Uuid> = Vec::new();
    let mut members: HashMap<Uuid, Vec<&NodeRow>> = HashMap::new();
    for r in rows {
        if !members.contains_key(&r.group_id) {
            order.push(r.group_id);
        }
        members.entry(r.group_id).or_default().push(r);
    }
    let pick = |list: &[&NodeRow]| -> usize {
        locale
            .and_then(|l| list.iter().position(|r| r.locale == l))
            .or_else(|| list.iter().position(|r| r.locale == default_locale))
            .or_else(|| list.iter().position(|r| r.id == r.group_id))
            .unwrap_or(0)
    };
    let rep: HashMap<Uuid, &NodeRow> = members.iter().map(|(g, list)| (*g, list[pick(list)])).collect();
    let present: HashSet<Uuid> = order.iter().copied().collect();
    let parent_of = |g: &Uuid| places.get(g).and_then(|p| p.0).filter(|p| present.contains(p) && p != g);
    let position_of = |g: &Uuid| places.get(g).and_then(|p| p.1);
    // siblings by position (missing places last), then by age (stable sort)
    let mut sorted = order.clone();
    sorted.sort_by_key(|g| (position_of(g).is_none(), position_of(g).unwrap_or(0)));
    let mut children: HashMap<Option<Uuid>, Vec<Uuid>> = HashMap::new();
    for g in &sorted {
        children.entry(parent_of(g)).or_default().push(*g);
    }
    let mut out = Vec::with_capacity(order.len());
    let mut seen: HashSet<Uuid> = HashSet::new();
    // Iterative visit: the stack holds (group, depth) and the children are pushed in reverse
    let mut stack: Vec<(Uuid, usize)> = children.get(&None).into_iter().flatten().rev().map(|g| (*g, 0)).collect();
    loop {
        while let Some((g, depth)) = stack.pop() {
            if !seen.insert(g) {
                continue;
            }
            let r = rep[&g];
            let parent = parent_of(&g).map(|p| rep[&p].id);
            let mut translations: Vec<&&NodeRow> = members[&g].iter().collect();
            translations.sort_by(|a, b| a.locale.cmp(&b.locale));
            let translations: Vec<Value> = translations
                .into_iter()
                .map(|t| {
                    json!({"id": t.id, "slug": t.slug, "title": t.title, "locale": t.locale, "status": t.status, "is_visible": t.visible})
                })
                .collect();
            out.push(json!({
                "id": r.id, "group_id": g, "slug": r.slug, "title": r.title, "locale": r.locale, "status": r.status,
                "parent_id": parent, "position": position_of(&g).unwrap_or(0), "depth": depth, "is_visible": r.visible,
                "translations": translations,
            }));
            stack.extend(children.get(&Some(g)).into_iter().flatten().rev().map(|c| (*c, depth + 1)));
        }
        // Anything not reached (a cycle in old data) still goes back to the root
        match sorted.iter().find(|g| !seen.contains(*g)) {
            Some(g) => stack.push((*g, 0)),
            None => break,
        }
    }
    out
}
