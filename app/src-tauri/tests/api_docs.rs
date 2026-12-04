//! Keeps docs/api.md honest: every example request in it works, and every route is documented.

mod common;

use common::api::Harness;
use schematic_vault_lib::api::ROUTES;

fn docs() -> String {
    let path = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("..").join("..").join("docs").join("api.md");
    std::fs::read_to_string(path).expect("docs/api.md exists")
}

/// (method, path, optional JSON body) for each request line in a ```http block; a POST's body is
/// the next ```json block.
fn examples(md: &str) -> Vec<(String, String, Option<String>)> {
    let mut out: Vec<(String, String, Option<String>)> = Vec::new();
    let mut block: Option<String> = None;
    let mut body = String::new();
    let mut want_body = false;
    for line in md.lines() {
        let t = line.trim();
        if let Some(lang) = t.strip_prefix("```") {
            match &block {
                None => {
                    block = Some(lang.to_string());
                    body.clear();
                }
                Some(kind) => {
                    if kind == "json" && want_body {
                        if let Some(last) = out.last_mut() {
                            last.2 = Some(body.clone());
                        }
                        want_body = false;
                    }
                    block = None;
                }
            }
            continue;
        }
        match block.as_deref() {
            Some("http") => {
                if let Some((m, p)) = t.split_once(' ')
                    && (m == "GET" || m == "POST")
                {
                    want_body = m == "POST";
                    out.push((m.to_string(), p.to_string(), None));
                }
            }
            Some("json") => {
                body.push_str(line);
                body.push('\n');
            }
            _ => {}
        }
    }
    out
}

fn fill(h: &Harness, s: &str) -> String {
    use schematic_vault_lib::db::SchematicRepository;
    let part = h.state.repo.parts(h.id_of("Iron")).unwrap()[0].id;
    s.replace("{id}", &h.id_of("Iron").to_string())
        .replace("{part}", &part.to_string())
        .replace("{scheme}", "builtin:gray")
        .replace("{category}", &h.farm_category.to_string())
        .replace("{savedFilter}", &h.saved_filter.to_string())
}

#[tokio::test]
async fn every_documented_request_succeeds() {
    let h = Harness::new();
    // The fixtures have no preview images; preview examples use one that does.
    use schematic_vault_lib::db::{NewSchematic, SchematicRepository};
    let png = schematic_vault_lib::litematic::preview_png(&[-1i32; 4]).unwrap();
    let with_preview = h.state.repo.insert_imported(&NewSchematic { preview_png: Some(png), ..common::sample("Preview") }).unwrap();
    let md = docs();
    let ex = examples(&md);
    assert!(ex.len() >= ROUTES.len(), "found only {} examples", ex.len());
    for (method, path, body) in ex {
        let path = if path.ends_with("preview.png") { path.replace("{id}", &with_preview.to_string()) } else { path };
        let path = fill(&h, &path);
        let r = match method.as_str() {
            "GET" => h.get(&path).await,
            _ => {
                let body = fill(&h, body.as_deref().expect("POST example has a json body"));
                h.post(&path, serde_json::from_str(&body).expect("example body is JSON")).await
            }
        };
        assert!(r.status.is_success(), "{method} {path} → {} {}", r.status, String::from_utf8_lossy(&r.body));
    }
}

#[test]
fn every_route_is_documented() {
    let md = docs();
    for (method, path) in ROUTES {
        assert!(md.contains(&format!("{method} /api/v1{path}")), "{method} /api/v1{path} is not in docs/api.md");
    }
}

#[tokio::test]
async fn route_list_matches_router() {
    let h = Harness::new();
    for (method, path) in ROUTES {
        let p = fill(&h, &format!("/api/v1{path}"));
        let r = if method == "GET" { h.get(&p).await } else { h.post(&p, serde_json::json!({})).await };
        let missing = r.status == 404 && r.json()["error"]["message"] == "no such endpoint";
        assert!(!missing, "{method} {path} is listed in ROUTES but not routed");
    }
}
