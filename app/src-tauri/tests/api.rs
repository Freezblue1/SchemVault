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
