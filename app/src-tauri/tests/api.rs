mod common;

use axum::body::Body;
use axum::http::{Request, StatusCode};
use common::api::{Harness, PORT};

// ---- auth and basics ----

#[tokio::test]
async fn missing_or_wrong_token_is_unauthorized() {
    let h = Harness::new();
    for auth in [None, Some("Bearer nope".to_string()), Some(h.token.clone())] {
        let mut req = Request::builder().uri("/api/v1/status").header("host", format!("127.0.0.1:{PORT}"));
        if let Some(a) = &auth {
            // The bare token without "Bearer " is also refused.
            req = req.header("authorization", a);
        }
        let r = h.send(req.body(Body::empty()).unwrap()).await;
        assert_eq!(r.status, StatusCode::UNAUTHORIZED, "{auth:?}");
        assert_eq!(r.json()["error"]["code"], "unauthorized");
    }
}

#[tokio::test]
async fn foreign_host_is_forbidden() {
    let h = Harness::new();
    let send = |host: String| {
        let req = Request::builder()
            .uri("/api/v1/status")
            .header("host", host)
            .header("authorization", format!("Bearer {}", h.token))
            .body(Body::empty())
            .unwrap();
        h.send(req)
    };
    let r = send(format!("evil.example:{PORT}")).await;
    assert_eq!(r.status, StatusCode::FORBIDDEN);
    assert_eq!(r.json()["error"]["code"], "forbidden");
    assert_eq!(send("127.0.0.1:1".into()).await.status, StatusCode::FORBIDDEN);
    assert_eq!(send(format!("localhost:{PORT}")).await.status, StatusCode::OK);
    assert_eq!(send(format!("127.0.0.1:{PORT}")).await.status, StatusCode::OK);
}

#[tokio::test]
async fn no_cors_headers() {
    let h = Harness::new();
    let req = Request::builder()
        .uri("/api/v1/status")
        .header("host", format!("127.0.0.1:{PORT}"))
        .header("authorization", format!("Bearer {}", h.token))
        .header("origin", "https://evil.example")
        .body(Body::empty())
        .unwrap();
    let r = h.send(req).await;
    assert!(r.headers.keys().all(|k| !k.as_str().starts_with("access-control")));
}

#[tokio::test]
async fn status_reports_counts() {
    let h = Harness::new();
    let r = h.get("/api/v1/status").await;
    assert_eq!(r.status, StatusCode::OK);
    let j = r.json();
    assert_eq!(j["app"], "Schematic Vault");
    assert_eq!(j["appVersion"], "9.9.9");
    assert_eq!(j["apiVersion"], 1);
    assert_eq!(j["schematicCount"], 8);
}

#[tokio::test]
async fn categories_listed() {
    let h = Harness::new();
    let j = h.get("/api/v1/categories").await.json();
    let farm = j.as_array().unwrap().iter().find(|c| c["name"] == "Farm").unwrap();
    assert_eq!(farm["schematicCount"], 2);
    assert_eq!(farm["id"], h.farm_category.to_string());
}

#[tokio::test]
async fn fields_for_category_include_global_fields() {
    let h = Harness::new();
    let j = h.get(&format!("/api/v1/fields?category={}", h.farm_category)).await.json();
    let names: Vec<&str> = j.as_array().unwrap().iter().map(|f| f["name"].as_str().unwrap()).collect();
    assert!(names.contains(&"Output items"));
    assert!(names.contains(&"Supported versions"));
    // Without a category: only fields for every category (none by default).
    let j = h.get("/api/v1/fields").await.json();
    assert!(j.as_array().unwrap().iter().all(|f| f["categoryId"].is_null()));
    assert_eq!(h.get("/api/v1/fields?category=nope").await.status, StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn saved_filters_listed() {
    let h = Harness::new();
    let j = h.get("/api/v1/saved-filters").await.json();
    assert_eq!(j[0]["name"], "Farms");
    assert_eq!(j[0]["id"], h.saved_filter.to_string());
    assert_eq!(j[0]["definition"]["category"], h.farm_category.to_string());
}

#[tokio::test]
async fn unknown_route_is_json_404() {
    let h = Harness::new();
    let r = h.get("/api/v1/nothing-here").await;
    assert_eq!(r.status, StatusCode::NOT_FOUND);
    assert_eq!(r.json()["error"]["code"], "not_found");
}

// ---- schematic search, details, previews ----

use schematic_vault_lib::db::{CategoryFilter, FilterDefinition, NewSchematic, SchematicRepository, Sort};

fn names(j: &serde_json::Value) -> Vec<String> {
    j["items"].as_array().unwrap().iter().map(|i| i["name"].as_str().unwrap().to_string()).collect()
}

fn direct_count(h: &Harness, f: FilterDefinition) -> usize {
    h.state.repo.query(&f, &Sort::default(), &[]).unwrap().items.len()
}

#[tokio::test]
async fn search_and_filters_narrow_results() {
    let h = Harness::new();
    let all = h.get("/api/v1/schematics").await.json();
    assert_eq!(all["total"], 8);
    assert_eq!(names(&h.get("/api/v1/schematics?search=iron").await.json()), ["Iron 256 Pod OW"]);
    assert_eq!(h.get(&format!("/api/v1/schematics?category={}", h.farm_category)).await.json()["total"], 2);
    assert_eq!(h.get("/api/v1/schematics?category=none").await.json()["total"], 6);
    assert_eq!(h.get("/api/v1/schematics?favorite=true").await.json()["total"], 1);
    let compatible = h.get("/api/v1/schematics?compatibleWith=1.21").await.json();
    let expected = direct_count(&h, FilterDefinition { compatible_with: Some("1.21".into()), ..Default::default() });
    assert_eq!(compatible["total"], expected);
    assert!(expected > 0 && expected < 8);
    assert_eq!(h.get("/api/v1/schematics?favorite=maybe").await.status, StatusCode::BAD_REQUEST);
    assert_eq!(h.get("/api/v1/schematics?category=nope").await.status, StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn compatible_with_unknown_label_is_bad_request() {
    let h = Harness::new();
    let r = h.get("/api/v1/schematics?compatibleWith=1.99").await;
    assert_eq!(r.status, StatusCode::BAD_REQUEST);
    assert_eq!(r.json()["error"]["code"], "bad_request");
    assert_eq!(h.get("/api/v1/schematics?compatibleWith=1.21.x").await.status, StatusCode::OK);
}

#[tokio::test]
async fn saved_filter_is_the_base() {
    let h = Harness::new();
    let base = format!("/api/v1/schematics?savedFilter={}", h.saved_filter);
    assert_eq!(h.get(&base).await.json()["total"], 2);
    assert_eq!(names(&h.get(&format!("{base}&search=lag")).await.json()), ["Lag Friendly Cobblestone Farm v5.0"]);
    // Other parameters replace the saved values.
    assert_eq!(h.get(&format!("{base}&category=none")).await.json()["total"], 6);
    assert_eq!(h.get(&format!("/api/v1/schematics?savedFilter={}", uuid::Uuid::new_v4())).await.status, StatusCode::NOT_FOUND);
    assert_eq!(h.get("/api/v1/schematics?savedFilter=nope").await.status, StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn sort_by_name_desc() {
    let h = Harness::new();
    let got = names(&h.get("/api/v1/schematics?sort=name&desc=true").await.json());
    let mut expected: Vec<String> = h.ids.iter().map(|(_, n)| n.clone()).collect();
    expected.reverse();
    assert_eq!(got, expected);
    // Default is by name, ascending.
    assert_eq!(names(&h.get("/api/v1/schematics").await.json())[0], h.ids[0].1);
    assert_eq!(h.get("/api/v1/schematics?sort=bogus").await.status, StatusCode::BAD_REQUEST);
    let field = h.get(&format!("/api/v1/fields?category={}", h.farm_category)).await.json()[0]["id"].as_str().unwrap().to_string();
    assert_eq!(h.get(&format!("/api/v1/schematics?sort=field:{field}")).await.status, StatusCode::OK);
    assert_eq!(h.get("/api/v1/schematics?sort=field:nope").await.status, StatusCode::BAD_REQUEST);
}

async fn page(h: &Harness, q: &str) -> serde_json::Value {
    h.get(&format!("/api/v1/schematics?{q}")).await.json()
}

#[tokio::test]
async fn paging_clamps_and_reports_total() {
    let h = Harness::new();
    let p = page(&h, "limit=3").await;
    assert_eq!((p["items"].as_array().unwrap().len(), p["total"].as_u64(), p["limit"].as_u64(), p["offset"].as_u64()), (3, Some(8), Some(3), Some(0)));
    assert_eq!(names(&p), h.ids[..3].iter().map(|(_, n)| n.clone()).collect::<Vec<_>>());
    let p = page(&h, "limit=3&offset=6").await;
    assert_eq!(p["items"].as_array().unwrap().len(), 2);
    let p = page(&h, "offset=100").await;
    assert!(p["items"].as_array().unwrap().is_empty());
    assert_eq!(p["total"], 8);
    assert_eq!(page(&h, "limit=0").await["limit"], 1);
    assert_eq!(page(&h, "limit=100000").await["limit"], 500);
    assert_eq!(page(&h, "").await["limit"], 50);
    for bad in ["limit=-1", "offset=-1", "limit=ten"] {
        let r = h.get(&format!("/api/v1/schematics?{bad}")).await;
        assert_eq!(r.status, StatusCode::BAD_REQUEST, "{bad}");
        assert_eq!(r.json()["error"]["code"], "bad_request");
    }
}

#[tokio::test]
async fn post_query_accepts_full_filter() {
    let h = Harness::new();
    let body = serde_json::json!({
        "filter": { "category": h.farm_category.to_string(), "search": "lag" },
        "limit": 10
    });
    let r = h.post("/api/v1/schematics/query", body).await;
    assert_eq!(r.status, StatusCode::OK);
    assert_eq!(names(&r.json()), ["Lag Friendly Cobblestone Farm v5.0"]);
    let expected = direct_count(&h, FilterDefinition { category: CategoryFilter::Id(h.farm_category), ..Default::default() });
    assert_eq!(h.post("/api/v1/schematics/query", serde_json::json!({ "filter": { "category": h.farm_category.to_string() } })).await.json()["total"], expected);
    let r = h.post("/api/v1/schematics/query", serde_json::json!({ "filter": "nonsense" })).await;
    assert_eq!(r.status, StatusCode::BAD_REQUEST);
    assert_eq!(r.json()["error"]["code"], "bad_request");
}

#[tokio::test]
async fn detail_has_preview_url_not_base64() {
    let h = Harness::new();
    let id = h.id_of("Iron");
    let j = h.get(&format!("/api/v1/schematics/{id}")).await.json();
    assert_eq!(j["name"], "Iron 256 Pod OW");
    assert!(j.get("previewPngBase64").is_none());
    assert!(j["previewUrl"].is_null());
    assert!(j["materials"].as_array().unwrap().len() > 3);
}

#[tokio::test]
async fn preview_png_or_404() {
    let h = Harness::new();
    let png = schematic_vault_lib::litematic::preview_png(&[-1i32; 4]).unwrap();
    let id = h.state.repo.insert_imported(&NewSchematic { preview_png: Some(png.clone()), ..common::sample("With preview") }).unwrap();
    let j = h.get(&format!("/api/v1/schematics/{id}")).await.json();
    assert_eq!(j["previewUrl"], format!("/api/v1/schematics/{id}/preview.png"));
    let r = h.get(&format!("/api/v1/schematics/{id}/preview.png")).await;
    assert_eq!(r.status, StatusCode::OK);
    assert_eq!(r.headers["content-type"], "image/png");
    assert_eq!(r.body, png);
    let r = h.get(&format!("/api/v1/schematics/{}/preview.png", h.id_of("Iron"))).await;
    assert_eq!(r.status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn bad_and_unknown_ids() {
    let h = Harness::new();
    assert_eq!(h.get("/api/v1/schematics/nope").await.status, StatusCode::BAD_REQUEST);
    let r = h.get(&format!("/api/v1/schematics/{}", uuid::Uuid::new_v4())).await;
    assert_eq!(r.status, StatusCode::NOT_FOUND);
    assert_eq!(r.json()["error"]["code"], "not_found");
    assert_eq!(h.get(&format!("/api/v1/schematics/{}/preview.png", uuid::Uuid::new_v4())).await.status, StatusCode::NOT_FOUND);
}

// ---- schemes, recolor plans, downloads ----

use schematic_vault_lib::db::{ProtectedBlockRepository, SchemeRepository};
use schematic_vault_lib::litematic::Litematic;
use schematic_vault_lib::recolor::SchemeLine;

/// A user scheme "Barrels" that swaps hoppers for barrels; returns its key.
fn barrels(h: &Harness) -> String {
    let s = h.state.schemes.create("Barrels").unwrap();
    let id = uuid::Uuid::parse_str(&s.key).unwrap();
    h.state.schemes.set_lines(id, &[SchemeLine { source: "hopper".into(), target: "barrel".into(), fallback: None }]).unwrap();
    s.key
}

fn palette_names(bytes: &[u8]) -> Vec<String> {
    let lit = Litematic::from_bytes(bytes).unwrap();
    lit.regions().unwrap().into_iter().flat_map(|r| r.palette.into_iter().map(|p| p.name)).collect()
}

#[tokio::test]
async fn schemes_listed_builtins_first() {
    let h = Harness::new();
    let key = barrels(&h);
    let j = h.get("/api/v1/schemes").await.json();
    let keys: Vec<&str> = j.as_array().unwrap().iter().map(|s| s["key"].as_str().unwrap()).collect();
    assert_eq!(keys.len(), 18);
    assert_eq!(keys[0], "builtin:white");
    assert_eq!(keys[16], "builtin:cobblestone");
    assert_eq!(keys[17], key);
    assert_eq!(j[17]["lines"][0]["target"], "barrel");
}

#[tokio::test]
async fn recolor_plan_respects_protected() {
    let h = Harness::new();
    let key = barrels(&h);
    let iron = h.id_of("Iron");
    let j = h.get(&format!("/api/v1/schematics/{iron}/recolor?scheme={key}")).await.json();
    assert_eq!(j["changes"][0]["outcome"]["kind"], "replaced");
    assert!(j["changes"][0]["count"].as_u64().unwrap() > 0);
    h.state.protected.set(iron, &["hopper".into()]).unwrap();
    let j = h.get(&format!("/api/v1/schematics/{iron}/recolor?scheme={key}")).await.json();
    assert_eq!(j["changes"][0]["outcome"]["kind"], "protected");
    let gray = h.get(&format!("/api/v1/schematics/{iron}/recolor?scheme=builtin:gray")).await;
    assert_eq!(gray.status, StatusCode::OK);
    assert_eq!(gray.json()["changes"].as_array().unwrap().len(), 6);
}

#[tokio::test]
async fn file_without_scheme_is_original_bytes() {
    let h = Harness::new();
    let iron = h.id_of("Iron");
    let r = h.get(&format!("/api/v1/schematics/{iron}/file")).await;
    assert_eq!(r.status, StatusCode::OK);
    assert_eq!(r.headers["content-type"], "application/octet-stream");
    let stored = h.state.repo.stored_path(iron).unwrap().unwrap();
    assert_eq!(r.body, std::fs::read(h.state.store.root().join(stored)).unwrap());
    let cd = r.headers["content-disposition"].to_str().unwrap();
    assert!(cd.starts_with("attachment; filename=\"Iron Farm 256 Pod OW.litematic\""), "{cd}");
}

#[tokio::test]
async fn file_with_scheme_is_recolored() {
    let h = Harness::new();
    let key = barrels(&h);
    let iron = h.id_of("Iron");
    let before = h.get(&format!("/api/v1/schematics/{iron}/file")).await.body;
    let r = h.get(&format!("/api/v1/schematics/{iron}/file?scheme={key}")).await;
    assert_eq!(r.status, StatusCode::OK);
    let names = palette_names(&r.body);
    assert!(names.iter().any(|n| n == "minecraft:barrel"));
    assert!(!names.iter().any(|n| n == "minecraft:hopper"));
    let cd = r.headers["content-disposition"].to_str().unwrap();
    assert!(cd.contains("filename=\"Iron 256 Pod OW (Barrels).litematic\""), "{cd}");
    // The stored original is untouched.
    assert_eq!(h.get(&format!("/api/v1/schematics/{iron}/file")).await.body, before);
    // Protected blocks are respected in downloads too.
    h.state.protected.set(iron, &["hopper".into()]).unwrap();
    let names = palette_names(&h.get(&format!("/api/v1/schematics/{iron}/file?scheme={key}")).await.body);
    assert!(names.iter().any(|n| n == "minecraft:hopper"));
}

#[tokio::test]
async fn download_name_is_safe_and_utf8() {
    let h = Harness::new();
    let lava = h.id_of("72k岩浆机v2");
    let r = h.get(&format!("/api/v1/schematics/{lava}/file")).await;
    let cd = r.headers["content-disposition"].to_str().unwrap();
    assert!(cd.contains("filename=\"72k___v2.litematic\""), "{cd}");
    assert!(cd.contains("filename*=UTF-8''72k%E5%B2%A9%E6%B5%86%E6%9C%BAv2%2Elitematic"), "{cd}");
}

async fn sub(h: &Harness, id: uuid::Uuid, rest: &str) -> StatusCode {
    h.get(&format!("/api/v1/schematics/{id}/{rest}")).await.status
}

#[tokio::test]
async fn unknown_scheme_is_404_missing_scheme_is_400() {
    let h = Harness::new();
    let iron = h.id_of("Iron");
    assert_eq!(sub(&h, iron, "recolor").await, StatusCode::BAD_REQUEST);
    assert_eq!(sub(&h, iron, "recolor?scheme=builtin:quartz").await, StatusCode::NOT_FOUND);
    assert_eq!(sub(&h, iron, &format!("recolor?scheme={}", uuid::Uuid::new_v4())).await, StatusCode::NOT_FOUND);
    assert_eq!(sub(&h, iron, "file?scheme=nope").await, StatusCode::BAD_REQUEST);
    assert_eq!(h.get(&format!("/api/v1/schematics/{}/file", uuid::Uuid::new_v4())).await.status, StatusCode::NOT_FOUND);
}
