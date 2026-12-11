//! Pure rules of the module: internal links, differences between revisions, tree validation.

use regex::Regex;
use std::{collections::HashMap, sync::LazyLock};
use unicode_normalization::UnicodeNormalization;
use uuid::Uuid;

/// Maximum depth of the tree (the roots are at 0).
pub const MAX_DEPTH: usize = 8;
/// Revisions kept per post: the oldest beyond the limit are discarded.
pub const MAX_REVISIONS: i32 = 200;
/// Internal links extracted from a single content.
pub const MAX_WIKILINKS: usize = 200;
/// Maximum number of cells in the revision diff matrix, including its boundary row and column.
const MAX_DIFF_CELLS: usize = 4_000_000;

fn diff_cell_count(n: usize, m: usize, budget: usize) -> Option<usize> {
    n.checked_add(1)?.checked_mul(m.checked_add(1)?).filter(|&cells| cells <= budget)
}

fn intern_line<'a>(line_ids: &mut HashMap<&'a str, u32>, line: &'a str) -> u32 {
    let next_id = line_ids.len() as u32;
    *line_ids.entry(line).or_insert(next_id)
}

// `[[target]]` or `[[target|text]]`. The WYSIWYG editor may save the brackets with a backslash
// (`\[\[x\]\]`): both forms are accepted.
static WIKILINK: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?:\\?\[){2}([^\[\]\n|]{1,200}?)(?:\|([^\[\]\n]{0,200}?))?(?:\\?\]){2}").expect("regex valida")
});
static FENCE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?ms)^(```|~~~).*?^(?:```|~~~)[ \t]*$").expect("regex valida"));
static INLINE_CODE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"`[^`\n]*`").expect("regex valida"));

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WikiLink {
    pub target: String,
    pub label: Option<String>,
}

/// Normalizes the target of a link as a slug: lower case, without accents, only `[a-z0-9]`
/// separated by a hyphen. Empty if nothing remains.
pub fn slugify(raw: &str) -> String {
    let mut out = String::new();
    for c in raw.replace('\\', "").nfkd().filter(|c| !('\u{300}'..='\u{36f}').contains(c)) {
        if c.is_ascii_alphanumeric() {
            out.push(c.to_ascii_lowercase());
        } else if !out.is_empty() && !out.ends_with('-') {
            out.push('-');
        }
    }
    out.trim_end_matches('-').chars().take(255).collect()
}

/// The internal links of the Markdown, in order, ignoring code blocks and fragments. At most
/// [`MAX_WIKILINKS`]; targets that do not produce a slug are discarded, and so are the snippet
/// tags `[[noct:...]]` (module `snippets`).
pub fn extract_wikilinks(markdown: &str) -> Vec<WikiLink> {
    let no_fences = FENCE.replace_all(markdown, "");
    let text = INLINE_CODE.replace_all(&no_fences, "");
    WIKILINK
        .captures_iter(&text)
        .filter_map(|c| {
            if c[1].replace('\\', "").trim_start().starts_with("noct:") {
                return None;
            }
            let target = slugify(&c[1]);
            if target.is_empty() {
                return None;
            }
            let label = c.get(2).map(|m| m.as_str().replace('\\', "").trim().to_string()).filter(|l| !l.is_empty());
            Some(WikiLink { target, label })
        })
        .take(MAX_WIKILINKS)
        .collect()
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hunk {
    pub op: &'static str,
    pub text: String,
}

fn push_line(hunks: &mut Vec<Hunk>, op: &'static str, line: &str) {
    match hunks.last_mut() {
        Some(h) if h.op == op => {
            h.text.push('\n');
            h.text.push_str(line);
        }
        _ => hunks.push(Hunk { op, text: line.to_string() }),
    }
}

/// Line diff between `a` and `b` (longest common subsequence, after removing the common prefix and
/// suffix). Beyond [`MAX_DIFF_CELLS`] the fine computation is not done: the middle block
/// is shown as all deleted and all inserted.
pub fn line_diff(a: &str, b: &str) -> Vec<Hunk> {
    let a: Vec<&str> = a.split('\n').collect();
    let b: Vec<&str> = b.split('\n').collect();
    let pre = a.iter().zip(&b).take_while(|(x, y)| x == y).count();
    let suf = a[pre..].iter().rev().zip(b[pre..].iter().rev()).take_while(|(x, y)| x == y).count();
    let (ma, mb) = (&a[pre..a.len() - suf], &b[pre..b.len() - suf]);

    let mut hunks = Vec::new();
    for l in &a[..pre] {
        push_line(&mut hunks, "equal", l);
    }
    let (n, m) = (ma.len(), mb.len());
    if let Some(cells) = diff_cell_count(n, m, MAX_DIFF_CELLS).filter(|_| n > 0 && m > 0) {
        // Compare line IDs in the matrix so each cell takes constant time.
        let mut line_ids = HashMap::new();
        let ma_ids: Vec<u32> = ma.iter().map(|line| intern_line(&mut line_ids, line)).collect();
        let mb_ids: Vec<u32> = mb.iter().map(|line| intern_line(&mut line_ids, line)).collect();
        // Each cell holds the LCS length for ma[i..] and mb[j..].
        let mut lcs = vec![0u32; cells];
        let width = m + 1;
        for i in (0..n).rev() {
            for j in (0..m).rev() {
                let cell = i * width + j;
                lcs[cell] = if ma_ids[i] == mb_ids[j] {
                    lcs[(i + 1) * width + j + 1] + 1
                } else {
                    lcs[(i + 1) * width + j].max(lcs[cell + 1])
                };
            }
        }
        let (mut i, mut j) = (0, 0);
        while i < n || j < m {
            if i < n && j < m && ma_ids[i] == mb_ids[j] {
                push_line(&mut hunks, "equal", ma[i]);
                i += 1;
                j += 1;
            } else if i < n && (j == m || lcs[(i + 1) * width + j] >= lcs[i * width + j + 1]) {
                push_line(&mut hunks, "delete", ma[i]);
                i += 1;
            } else {
                push_line(&mut hunks, "insert", mb[j]);
                j += 1;
            }
        }
    } else {
        ma.iter().for_each(|l| push_line(&mut hunks, "delete", l));
        mb.iter().for_each(|l| push_line(&mut hunks, "insert", l));
    }
    for l in &a[a.len() - suf..] {
        push_line(&mut hunks, "equal", l);
    }
    hunks
}

/// Checks that in the `post → parent` map no list of `ids` ends in a cycle, exceeds
/// [`MAX_DEPTH`] or points to a parent that does not belong to the Space.
pub fn check_parents(parents: &HashMap<Uuid, Option<Uuid>>, ids: &[Uuid]) -> Result<(), String> {
    for start in ids {
        let mut current = *start;
        let mut depth = 0;
        while let Some(parent) = parents.get(&current).copied().flatten() {
            if !parents.contains_key(&parent) {
                return Err(noct_core::tr!("wiki.parent_other_space"));
            }
            if parent == *start {
                return Err(noct_core::tr!("wiki.parent_cycle"));
            }
            depth += 1;
            if depth > MAX_DEPTH {
                return Err(noct_core::tr!("wiki.depth_exceeded", max = MAX_DEPTH));
            }
            current = parent;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slugify_strips_accents_and_punctuation() {
        assert_eq!(slugify("  Città  di Mare! "), "citta-di-mare");
        assert_eq!(slugify("a\\_b"), "a-b");
        assert_eq!(slugify("***"), "");
    }

    #[test]
    fn wikilinks_are_extracted_outside_code() {
        let md = "Vedi [[Guida rapida]] e [[api|la API]].\n```\n[[nel-codice]]\n```\nanche `[[inline]]` no, \\[\\[escape\\]\\] sì.";
        let links = extract_wikilinks(md);
        assert_eq!(
            links,
            vec![
                WikiLink { target: "guida-rapida".into(), label: None },
                WikiLink { target: "api".into(), label: Some("la API".into()) },
                WikiLink { target: "escape".into(), label: None },
            ]
        );
        assert!(extract_wikilinks("[[ ]] [[]] [[!!]]").is_empty());
        // snippet tags are not links, in both forms
        assert!(extract_wikilinks(r"[[noct:latest_posts]] \[\[noct:field:isbn\]\]").is_empty());
    }

    fn texts(h: &[Hunk]) -> Vec<(&str, &str)> {
        h.iter().map(|h| (h.op, h.text.as_str())).collect()
    }

    #[test]
    fn diff_groups_consecutive_lines() {
        let h = line_diff("a\nb\nc\nd", "a\nB\nX\nd");
        assert_eq!(texts(&h), [("equal", "a"), ("delete", "b\nc"), ("insert", "B\nX"), ("equal", "d")]);
        assert_eq!(texts(&line_diff("x", "x")), [("equal", "x")]);
        assert_eq!(texts(&line_diff("", "x")), [("delete", ""), ("insert", "x")]);
    }

    #[test]
    fn diff_finds_moved_insertions() {
        let h = line_diff("1\n2\n3", "1\n2\n2b\n3");
        assert_eq!(texts(&h), [("equal", "1\n2"), ("insert", "2b"), ("equal", "3")]);
    }

    #[test]
    fn diff_handles_empty_trimmed_middle_without_dp() {
        assert_eq!(texts(&line_diff("a\nz", "a\nx\nz")), [("equal", "a"), ("insert", "x"), ("equal", "z")]);
        assert_eq!(texts(&line_diff("a\nx\nz", "a\nz")), [("equal", "a"), ("delete", "x"), ("equal", "z")]);
        assert_eq!(texts(&line_diff("", "")), [("equal", "")]);
        assert_eq!(texts(&line_diff("x\n", "x")), [("equal", "x"), ("delete", "")]);
    }

    #[test]
    fn diff_matrix_budget_counts_allocated_cells() {
        assert_eq!(diff_cell_count(1, 2, 6), Some(6));
        assert_eq!(diff_cell_count(1, 2, 5), None);
        assert_eq!(diff_cell_count(usize::MAX, 1, usize::MAX), None);
    }

    #[test]
    fn diff_preserves_reconstruction_and_delete_first_ties() {
        let cases = [("a\nb", "b\na"), ("same\nsame\nend", "same\nend"), ("a\nb\nc", "a\nx\nc")];
        for (old, new) in cases {
            let hunks = line_diff(old, new);
            let old_lines =
                hunks.iter().filter(|h| h.op != "insert").map(|h| h.text.as_str()).collect::<Vec<_>>().join("\n");
            let new_lines =
                hunks.iter().filter(|h| h.op != "delete").map(|h| h.text.as_str()).collect::<Vec<_>>().join("\n");
            assert_eq!(old_lines, old);
            assert_eq!(new_lines, new);
        }
        assert_eq!(texts(&line_diff("a\nb", "b\na")), [("delete", "a"), ("equal", "b"), ("insert", "a")]);
    }

    #[test]
    fn parents_reject_cycles_depth_and_foreigners() {
        let ids: Vec<Uuid> = (0..12).map(|_| Uuid::new_v4()).collect();
        let mut m: HashMap<Uuid, Option<Uuid>> = ids.iter().map(|i| (*i, None)).collect();
        m.insert(ids[1], Some(ids[0]));
        assert!(check_parents(&m, &ids).is_ok());
        m.insert(ids[0], Some(ids[1]));
        assert!(check_parents(&m, &ids).unwrap_err().contains("sotto sé stessa"));
        m.insert(ids[0], None);
        m.insert(ids[2], Some(Uuid::new_v4()));
        assert!(check_parents(&m, &ids).unwrap_err().contains("non appartiene"));
        m.insert(ids[2], None);
        for w in 1..=9 {
            m.insert(ids[w], Some(ids[w - 1]));
        }
        assert!(check_parents(&m, &ids).unwrap_err().contains("livelli"));
    }
}
