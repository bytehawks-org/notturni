//! Generic files (CSV, JSON, XML) and the Drupal and Joomla presets: records of named fields, turned
//! into items through a [`Mapping`].

use super::xml::{self, Node};
use crate::{
    convert,
    model::{ContentFormat, Entry, Format, Item, Mapping, Options, Parsed, SourceStatus},
};
use serde_json::Value;

/// One record: field name -> value, in the order found.
type Record = Vec<(String, String)>;

/// Physical format of a preset file, from its first character.
fn sniff(text: &str) -> Format {
    match text.trim_start_matches('\u{feff}').trim_start().chars().next() {
        Some('<') => Format::Xml,
        Some('[' | '{') => Format::Json,
        _ => Format::Csv,
    }
}

fn records(text: &str, format: Format, options: &Options) -> Result<Vec<Record>, String> {
    let physical = if matches!(format, Format::Drupal | Format::Joomla) { sniff(text) } else { format };
    match physical {
        Format::Csv => csv_records(text),
        Format::Json => json_records(text, options.records.as_deref()),
        Format::Xml => xml_records(text, options.records.as_deref()),
        _ => Err("formato non generico".into()),
    }
}

/// Field names found in the first 200 records, in order of appearance.
fn field_names(records: &[Record]) -> Vec<String> {
    let mut fields: Vec<String> = Vec::new();
    for r in records.iter().take(200) {
        for (k, _) in r {
            if !fields.contains(k) {
                fields.push(k.clone());
            }
        }
    }
    fields
}

/// Number of records and their fields, without a mapping: the base of the mapping editor.
pub fn fields(text: &str, format: Format, options: &Options) -> Result<(usize, Vec<String>), String> {
    let records = records(text, format, options)?;
    Ok((records.len(), field_names(&records)))
}

pub fn parse(text: &str, format: Format, mapping: &Mapping, options: &Options) -> Result<Parsed, String> {
    let records = records(text, format, options)?;
    let fields = field_names(&records);
    let mut parsed = Parsed { fields, ..Parsed::default() };
    for (target, sources) in &mapping.0 {
        for s in sources {
            if !parsed.fields.contains(s) && !records.is_empty() {
                parsed.warnings.push(format!("{target}: campo '{s}' assente nei record"));
            }
        }
    }
    // presets read HTML; generic files follow the option
    let body_format = if format.is_mapped() && !matches!(format, Format::Drupal | Format::Joomla) {
        options.content_format
    } else {
        ContentFormat::Html
    };
    for r in &records {
        if let Some(entry) = entry(r, mapping, body_format) {
            parsed.entries.push(entry);
        }
    }
    Ok(parsed)
}

fn get<'a>(r: &'a Record, name: &str) -> Option<&'a str> {
    r.iter().find(|(k, _)| k == name).map(|(_, v)| v.trim()).filter(|v| !v.is_empty())
}

/// First non-empty value among the sources of `target`.
fn first<'a>(r: &'a Record, mapping: &Mapping, target: &str) -> Option<&'a str> {
    mapping.sources(target).iter().find_map(|s| get(r, s))
}

/// `None` for a record deleted in the source (not counted).
fn entry(r: &Record, mapping: &Mapping, body_format: ContentFormat) -> Option<Entry> {
    let status = first(r, mapping, "status").map_or(SourceStatus::Draft, convert::status);
    if status == SourceStatus::Trashed {
        return None;
    }
    let title = first(r, mapping, "title").unwrap_or_default().to_string();
    let body: Vec<&str> = mapping.sources("content").iter().filter_map(|s| get(r, s)).collect();
    if title.is_empty() {
        let hint = first(r, mapping, "slug").unwrap_or_default().to_string();
        return Some(Entry::Invalid { title: hint, error: "titolo vuoto".into() });
    }
    Some(Entry::Item(Box::new(Item {
        title,
        slug: first(r, mapping, "slug").map(convert::slug_of).unwrap_or_default(),
        excerpt: first(r, mapping, "excerpt").map(convert::strip_tags).filter(|e| !e.is_empty()),
        body: body.join("\n\n"),
        body_format,
        status,
        published_at: first(r, mapping, "published_at").and_then(convert::date),
        tags: first(r, mapping, "tags").map(convert::split_tags).unwrap_or_default(),
        category: first(r, mapping, "category")
            .map(|c| convert::split_tags(c).into_iter().next().unwrap_or_default())
            .filter(|c| !c.is_empty()),
        cover_url: first(r, mapping, "cover_image").map(|s| first_url(s).to_string()),
        locale: first(r, mapping, "locale").and_then(convert::locale),
        custom_fields: custom_fields(r, mapping),
    })))
}

/// Custom field values of a record: `cf_<key>` (generic files of Notturni), `field_<key>` (Drupal) and the
/// JSON object `fields` (Joomla). Fields already read through the mapping are left out.
fn custom_fields(r: &Record, mapping: &Mapping) -> Vec<(String, String)> {
    let mapped = |k: &str| mapping.0.iter().any(|(_, sources)| sources.iter().any(|s| s == k));
    let mut out = Vec::new();
    for (k, v) in r {
        if mapped(k) {
            continue;
        }
        if let Some(key) = k.strip_prefix("cf_").or_else(|| k.strip_prefix("field_")) {
            out.push((key.to_string(), v.clone()));
        } else if k == "fields"
            && let Ok(Value::Object(obj)) = serde_json::from_str::<Value>(v)
        {
            for (key, val) in obj {
                let text = match val {
                    Value::String(s) => s,
                    Value::Null => continue,
                    other => other.to_string(),
                };
                out.push((key, text));
            }
        }
    }
    out
}

/// A field may hold an `<img>` tag or several URLs: the first URL.
fn first_url(s: &str) -> &str {
    if let Some(start) = s.find("src=\"") {
        let rest = &s[start + 5..];
        return rest.split('"').next().unwrap_or_default();
    }
    s.split([',', ' ', '\n']).find(|p| !p.is_empty()).unwrap_or_default()
}

// ---- CSV ----------------------------------------------------------------------------------------------------

fn csv_records(text: &str) -> Result<Vec<Record>, String> {
    let text = text.trim_start_matches('\u{feff}');
    let header = text.lines().next().unwrap_or_default();
    let delimiter = b",;\t".iter().copied().max_by_key(|d| header.bytes().filter(|b| b == d).count()).unwrap_or(b',');
    let mut reader = csv::ReaderBuilder::new().delimiter(delimiter).flexible(true).from_reader(text.as_bytes());
    let headers: Vec<String> =
        reader.headers().map_err(|e| e.to_string())?.iter().map(|h| h.trim().to_string()).collect();
    let mut out = Vec::new();
    for row in reader.records() {
        let row = row.map_err(|e| e.to_string())?;
        out.push(headers.iter().cloned().zip(row.iter().map(str::to_string)).collect());
    }
    Ok(out)
}

// ---- JSON ---------------------------------------------------------------------------------------------------

/// Flattens a value: nested objects become dotted names, lists are joined with `, `.
fn flatten(prefix: &str, v: &Value, out: &mut Record) {
    let push = |out: &mut Record, k: &str, s: String| match out.iter_mut().find(|(n, _)| n == k) {
        Some((_, old)) if !s.is_empty() => {
            if old.is_empty() {
                *old = s;
            } else {
                old.push_str(", ");
                old.push_str(&s);
            }
        }
        Some(_) => {}
        None => out.push((k.to_string(), s)),
    };
    match v {
        Value::Object(map) => {
            for (k, child) in map {
                let name = if prefix.is_empty() { k.clone() } else { format!("{prefix}.{k}") };
                flatten(&name, child, out);
            }
        }
        Value::Array(list) => {
            for child in list {
                flatten(prefix, child, out);
            }
            if list.is_empty() {
                push(out, prefix, String::new());
            }
        }
        Value::Null => push(out, prefix, String::new()),
        Value::String(s) => push(out, prefix, s.clone()),
        other => push(out, prefix, other.to_string()),
    }
}

fn json_records(text: &str, path: Option<&str>) -> Result<Vec<Record>, String> {
    let root: Value = serde_json::from_str(text.trim_start_matches('\u{feff}')).map_err(|e| e.to_string())?;
    let list = match path {
        Some(p) => p.split('.').try_fold(&root, |v, k| v.get(k)).ok_or_else(|| format!("percorso '{p}' assente"))?,
        None => &root,
    };
    let list = match list {
        Value::Array(items) => {
            // phpMyAdmin: [{"type":"header"}, {"type":"table","name":..,"data":[...]}]
            match items.iter().find(|i| i.get("type").and_then(Value::as_str) == Some("table")) {
                Some(table) => table.get("data").and_then(Value::as_array).ok_or("tabella senza data")?,
                None => items,
            }
        }
        Value::Object(map) => {
            // the first list in the object (`{"nodes": [...]}`)
            map.values().find_map(Value::as_array).ok_or("nessun elenco di record nel file")?
        }
        _ => return Err("nessun elenco di record nel file".into()),
    };
    Ok(list
        .iter()
        .filter(|v| v.is_object())
        .map(|v| {
            let mut r = Record::new();
            flatten("", v, &mut r);
            r
        })
        .collect())
}

// ---- XML ----------------------------------------------------------------------------------------------------

fn xml_record(node: &Node) -> Record {
    let mut r = Record::new();
    for a in &node.attrs {
        r.push((format!("@{}", a.0), a.1.clone()));
    }
    for c in &node.children {
        // phpMyAdmin: <column name="title">...</column>
        let name =
            if c.local() == "column" { c.attr("name").unwrap_or("column").to_string() } else { c.local().to_string() };
        let value = if c.children.is_empty() {
            c.text.clone()
        } else {
            // nested values (`<field_tags><item>a</item><item>b</item></field_tags>`)
            c.children.iter().map(|x| x.text.trim()).filter(|t| !t.is_empty()).collect::<Vec<_>>().join(", ")
        };
        match r.iter_mut().find(|(k, _)| *k == name) {
            Some((_, old)) => {
                old.push_str(", ");
                old.push_str(&value);
            }
            None => r.push((name, value)),
        }
    }
    r
}

fn xml_records(text: &str, element: Option<&str>) -> Result<Vec<Record>, String> {
    let root = xml::parse(text.trim_start_matches('\u{feff}'))?;
    let mut nodes: Vec<&Node> = Vec::new();
    match element {
        Some(name) => root.find_all(name, &mut nodes),
        None => {
            root.find_all("table", &mut nodes);
            // phpMyAdmin keeps the schema in <pma:structure_schemas>: only tables with columns are data
            nodes.retain(|n| n.children.iter().any(|c| c.local() == "column"));
            if nodes.is_empty() {
                // the repeated children of the deepest container (`<response><item>...`)
                let mut container = &root;
                while container.children.len() == 1 && !container.children[0].children.is_empty() {
                    container = &container.children[0];
                }
                nodes = container.children.iter().collect();
            }
        }
    }
    Ok(nodes.into_iter().map(xml_record).collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn mapping(v: Value) -> Mapping {
        Mapping::from_json(&v).unwrap()
    }

    fn items(p: &Parsed) -> Vec<&Item> {
        p.entries.iter().filter_map(|e| if let Entry::Item(i) = e { Some(i.as_ref()) } else { None }).collect()
    }

    #[test]
    fn csv_with_semicolons_and_a_mapping() {
        let text =
            "\u{feff}titolo;testo;stato;data;etichette\nUno;**ciao**;1;2023-11-14;a, b\n;vuoto;1;;\nDue;x;-2;;\n";
        let m = mapping(
            json!({"title": "titolo", "content": "testo", "status": "stato", "published_at": "data", "tags": "etichette"}),
        );
        let o = Options { content_format: ContentFormat::Markdown, ..Options::default() };
        let p = parse(text, Format::Csv, &m, &o).unwrap();
        assert_eq!(p.fields, vec!["titolo", "testo", "stato", "data", "etichette"]);
        assert_eq!(p.entries.len(), 2, "trashed row not counted");
        let it = items(&p);
        assert_eq!(
            (it[0].title.as_str(), it[0].status, it[0].body_format),
            ("Uno", SourceStatus::Published, ContentFormat::Markdown)
        );
        assert_eq!(it[0].tags, vec!["a", "b"]);
        assert!(matches!(p.entries[1], Entry::Invalid { .. }));
    }

    #[test]
    fn json_nested_and_phpmyadmin_joomla() {
        let text = r#"[{"type":"header","version":"5"},{"type":"table","name":"jos_content","data":[
            {"id":"1","title":"Articolo","alias":"articolo","introtext":"<p>Intro</p>","fulltext":"<p>Resto</p>","state":"1",
             "publish_up":"2023-11-14 22:13:20","metakey":"uno, due","language":"it-IT"}]}]"#;
        let preset = mapping(Format::Joomla.preset().unwrap());
        let p = parse(text, Format::Joomla, &preset, &Options::default()).unwrap();
        let it = items(&p);
        assert_eq!(it.len(), 1);
        assert_eq!(it[0].body, "<p>Intro</p>\n\n<p>Resto</p>");
        assert_eq!((it[0].slug.as_str(), it[0].locale.as_deref()), ("articolo", Some("it")));
        assert_eq!(it[0].published_at, noct_core::Timestamp::from_unix(1_700_000_000));

        let nested = r#"{"meta":{"n":1},"nodes":[{"title":"A","body":{"value":"<p>x</p>"},"field_tags":[{"name":"t1"},{"name":"t2"}],"path":"/blog/a-post"}]}"#;
        let m = mapping(json!({"title": "title", "content": "body.value", "tags": "field_tags.name", "slug": "path"}));
        let p = parse(nested, Format::Json, &m, &Options::default()).unwrap();
        let it = items(&p);
        assert_eq!((it[0].tags.clone(), it[0].slug.as_str()), (vec!["t1".to_string(), "t2".to_string()], "a-post"));
    }

    #[test]
    fn xml_generic_and_drupal_views_export() {
        let text = r#"<?xml version="1.0"?><response><item><title>Nodo</title><body>&lt;p&gt;Testo&lt;/p&gt;</body><status>1</status><created>1700000000</created><field_tags><item>x</item><item>y</item></field_tags><field_image>&lt;img src="https://example.com/i.jpg" alt=""&gt;</field_image></item><item><title>Altro</title><body>b</body><status>0</status></item></response>"#;
        let preset = mapping(Format::Drupal.preset().unwrap());
        let p = parse(text, Format::Drupal, &preset, &Options::default()).unwrap();
        let it = items(&p);
        assert_eq!(it.len(), 2);
        assert_eq!(it[0].tags, vec!["x", "y"]);
        assert_eq!(it[0].cover_url.as_deref(), Some("https://example.com/i.jpg"));
        assert_eq!(it[1].status, SourceStatus::Draft);
        let records = parse(
            "<a><post id=\"1\"><t>A</t><c>b</c></post></a>",
            Format::Xml,
            &mapping(json!({"title": "t", "content": "c"})),
            &Options { records: Some("post".into()), ..Options::default() },
        )
        .unwrap();
        assert_eq!(records.fields, vec!["@id", "t", "c"]);
    }

    #[test]
    fn custom_fields_of_the_three_shapes() {
        let pair = |k: &str, v: &str| (k.to_string(), v.to_string());
        let text = "title,content,cf_isbn,field_pages,field_tags,fields\nUno,x,978-88,12,a,\"{\"\"mood\"\":\"\"calmo\"\",\"\"n\"\":3}\"\n";
        let m = mapping(json!({"title": "title", "content": "content", "tags": "field_tags"}));
        let parsed = parse(text, Format::Csv, &m, &Options::default()).unwrap();
        let it = items(&parsed);
        assert_eq!(
            it[0].custom_fields,
            vec![pair("isbn", "978-88"), pair("pages", "12"), pair("mood", "calmo"), pair("n", "3")],
            "mapped fields are not custom fields"
        );
    }
}
