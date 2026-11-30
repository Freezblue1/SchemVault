//! An in-memory library behind the API router, with request helpers.

use std::path::PathBuf;

use axum::body::Body;
use axum::http::{HeaderMap, Request, StatusCode};
use axum::Router;
use http_body_util::BodyExt;
use schematic_vault_lib::api::{router, ApiState};
use schematic_vault_lib::db::{
    CategoryRepository, Db, FilterDefinition, SavedFilterRepository, SchematicEdit, SchematicRepository, Sort,
    SqliteSavedFilterRepository,
};
use schematic_vault_lib::import::import_paths;
use schematic_vault_lib::library::FileStore;
use tower::ServiceExt;
use uuid::Uuid;

use super::repos_on;

pub const PORT: u16 = 40123;

pub struct Harness {
    pub router: Router,
    pub token: String,
    pub state: ApiState,
    /// Every imported schematic, sorted by name.
    pub ids: Vec<(Uuid, String)>,
    pub farm_category: Uuid,
    pub saved_filter: Uuid,
    _data: tempfile::TempDir,
}

pub struct Reply {
    pub status: StatusCode,
    pub headers: HeaderMap,
    pub body: Vec<u8>,
}

impl Reply {
    pub fn json(&self) -> serde_json::Value {
        serde_json::from_slice(&self.body).unwrap_or_else(|_| panic!("not JSON: {}", String::from_utf8_lossy(&self.body)))
    }
}

impl Harness {
    /// The 8 fixtures imported; "Iron Farm 256 Pod OW" and "Lag Friendly Cobblestone Farm v5.0" are
    /// in Farm; one saved filter ("Farms") selects the Farm category.
    pub fn new() -> Harness {
        let data = tempfile::tempdir().unwrap();
        let db = Db::open_in_memory().unwrap();
        let r = repos_on(db.clone());
        let store = FileStore::new(data.path().to_path_buf());
        let fixtures = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests").join("fixtures");
        let report = import_paths(&[fixtures], &r.schematics, &store, &mut |_| {});
        assert_eq!(report.imported.len(), 8);
        let farm = r.categories.list().unwrap().into_iter().find(|c| c.name == "Farm").unwrap().id;
        let items = r.schematics.query(&FilterDefinition::default(), &Sort::default(), &[]).unwrap().items;
        for s in &items {
            if s.name.starts_with("Iron") || s.name.starts_with("Lag") {
                let d = r.schematics.get(s.id).unwrap().unwrap();
                let e = SchematicEdit {
                    name: d.name,
                    category_id: Some(farm),
                    description: d.description,
                    author: d.author,
                    source_url: d.source_url,
                    notes: d.notes,
                    favorite: s.name.starts_with("Iron"),
                };
                r.schematics.update(s.id, &e).unwrap();
            }
        }
        let saved = SqliteSavedFilterRepository::new(db.clone());
        let def = FilterDefinition { category: schematic_vault_lib::db::CategoryFilter::Id(farm), ..Default::default() };
        let saved_filter = saved.create("Farms", &def).unwrap().id;
        let mut ids: Vec<(Uuid, String)> = items.into_iter().map(|s| (s.id, s.name)).collect();
        ids.sort_by(|a, b| a.1.to_lowercase().cmp(&b.1.to_lowercase()));

        let state = ApiState {
            repo: r.schematics.clone(),
            categories: r.categories.clone(),
            fields: r.fields.clone(),
            saved_filters: saved,
            schemes: r.schemes.clone(),
            protected: r.protected.clone(),
            store,
            app_version: "9.9.9".into(),
        };
        let token = "a".repeat(64);
        Harness { router: router(state.clone(), token.clone(), PORT), token, state, ids, farm_category: farm, saved_filter, _data: data }
    }

    pub fn id_of(&self, name_prefix: &str) -> Uuid {
        self.ids.iter().find(|(_, n)| n.starts_with(name_prefix)).unwrap().0
    }

    pub async fn send(&self, req: Request<Body>) -> Reply {
        let res = self.router.clone().oneshot(req).await.unwrap();
        let status = res.status();
        let headers = res.headers().clone();
        let body = res.into_body().collect().await.unwrap().to_bytes().to_vec();
        Reply { status, headers, body }
    }

    fn request(&self, method: &str, path: &str) -> axum::http::request::Builder {
        Request::builder()
            .method(method)
            .uri(path)
            .header("host", format!("127.0.0.1:{PORT}"))
            .header("authorization", format!("Bearer {}", self.token))
    }

    pub async fn get(&self, path: &str) -> Reply {
        self.send(self.request("GET", path).body(Body::empty()).unwrap()).await
    }

    pub async fn post(&self, path: &str, json: serde_json::Value) -> Reply {
        let req = self.request("POST", path).header("content-type", "application/json").body(Body::from(json.to_string())).unwrap();
        self.send(req).await
    }
}
