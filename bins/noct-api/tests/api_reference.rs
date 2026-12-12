//! `docs/API_REFERENCE.md` is written by hand: this test keeps it in step with the `api.toml` manifests.
//! Every manifest route must have its row (`| VERB | `/path` |`), and the total in the introduction must match.
//! No database needed.

/// `(method, path)` of the `[[route]]` entries of an `api.toml`.
fn routes(api_toml: &str) -> Vec<(String, String)> {
    let mut out = Vec::new();
    for block in api_toml.split("[[route]]").skip(1) {
        // the block ends at the next table header
        let block = block.split("\n[").next().unwrap_or_default();
        let field = |name: &str| {
            block.lines().find_map(|l| {
                let (k, v) = l.split_once('=')?;
                (k.trim() == name).then(|| v.trim().trim_matches('"').to_string())
            })
        };
        if let (Some(m), Some(p)) = (field("method"), field("path")) {
            out.push((m, p));
        }
    }
    out
}

#[test]
fn every_manifest_route_is_documented_in_the_api_reference() {
    let doc = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../docs/API_REFERENCE.md")).unwrap();
    let mut missing = Vec::new();
    let mut total = 0;
    for m in noct_bundle::all().into_iter().filter(|m| m.name != "sandbox") {
        for (method, path) in routes(m.api_toml.unwrap_or_default()) {
            total += 1;
            if !doc.contains(&format!("| {method} | `{path}` |")) {
                missing.push(format!("{}: {method} {path}", m.name));
            }
        }
    }
    assert!(missing.is_empty(), "rotte senza riga in docs/API_REFERENCE.md:\n{}", missing.join("\n"));
    assert!(
        doc.contains(&format!("{total} from the `api.toml` manifests")),
        "il totale nell'introduzione di docs/API_REFERENCE.md non è {total}"
    );
}
