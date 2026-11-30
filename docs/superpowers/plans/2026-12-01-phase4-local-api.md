# Phase 4 — Local API Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** A read-only REST API on `127.0.0.1` with a per-launch token and a connection file, so the companion mod can browse the library and download (recolored) farms.

**Architecture:** An axum `Router` over an `ApiState` that holds clones of the same repositories the window uses. Middleware checks the token and the `Host` header. `api::start` binds `127.0.0.1:0` on Tauri's tokio runtime, writes the connection file, and returns a handle; the app's exit event shuts the server down and removes the file. Lookups shared with the Tauri commands (scheme by key, original file bytes, download name) move into the `recolor` and `library` modules.

**Tech Stack:** As before, plus `axum = "0.8"` and `tokio` (features `net`, `sync`); dev-dependencies `tower = { version = "0.5", features = ["util"] }`, `http-body-util = "0.1"`, and `tokio` with `macros` and `rt-multi-thread`.

**Spec:** `docs/superpowers/specs/2026-12-01-phase4-local-api-design.md`

## Global Constraints

- Bind `127.0.0.1` only. Port `0` (the OS picks one) on each launch.
- Token: 64 lowercase hex characters, new on each launch. Header `Authorization: Bearer <token>`. Missing or wrong → `401`. `Host` other than `127.0.0.1:<port>` or `localhost:<port>` → `403`. No CORS headers.
- All endpoints under `/api/v1/`; responses JSON in camelCase except the PNG and the file. Errors: `{"error":{"code","message"}}`, codes `unauthorized|forbidden|not_found|bad_request|internal`.
- Read-only: no endpoint changes data.
- Connection file `connection.json` in the app config dir (`%APPDATA%\com.schematicvault.app`), or in `SCHEMATIC_VAULT_DATA_DIR` when that's set. It's written atomically after the server listens and removed on exit. Fields: `apiVersion` (1), `baseUrl`, `port`, `token`, `appVersion`, `pid`, `startedAt`.
- Downloads are named like `Iron Farm (Gray).litematic`, using the same rules as the app's save dialog (characters invalid on Windows become `_`). An unrecolored download keeps the original file name.

## Review Focus

1. **Requests from a browser page (DNS rebinding):** a wrong `Host` gets `403` even with a valid token; no `Access-Control-Allow-Origin` header ever. (Task 1 test `foreign_host_is_forbidden`.)
2. **The app is closed or crashes:** the file is removed on normal exit; a stale file left by a crash has a `pid` the mod can check, and connecting to its port is refused. (Task 4 test `connection_file_removed_on_shutdown`; the stale case is documented in `docs/api.md`.)
3. **Paging past the end, `limit=0` or `limit=100000`:** an empty page, and limit clamped to 1..=500, with `total` always the full count. (Task 2 test `paging_clamps_and_reports_total`.)
4. **Unknown ids, unknown scheme keys, unknown version labels and bad UUIDs:** each gives `404` or `400` with a message, never `500`. (Task 2 and 3 tests.)
5. **Names with characters Windows doesn't allow, or non-ASCII names, in downloads:** `Content-Disposition` has an ASCII-safe `filename` and a UTF-8 `filename*`. (Task 3 test `download_name_is_safe_and_utf8`.)

---

### Task 1: API core, auth and simple endpoints

**Files:** Modify `Cargo.toml`; Create `src/api/mod.rs`, `src/api/error.rs`; Modify `src/lib.rs` (module); Test `tests/api.rs`, with a shared harness in `tests/common/api.rs`.

**Interfaces — Produces:**
- `api::ApiState { repo: SqliteSchematicRepository, categories, fields, saved_filters, schemes, protected, store: FileStore, app_version: String }` (Clone).
- `api::router(state: ApiState, token: String, port: u16) -> axum::Router`.
- `api::ApiError { status, code, message }` implementing `IntoResponse`; `From<DbError>`: `NotFound` → 404, `Invalid` → 400, anything else → 500.
- Endpoints: `GET /api/v1/status` → `{app:"Schematic Vault", appVersion, apiVersion:1, schematicCount}`; `/categories`; `/fields?category=<uuid|omitted>`; `/saved-filters`. An unknown path → `404 not_found`.
- Test harness `common::api::Harness { router, token, port, ids… }`: an in-memory library with the 8 fixtures imported into a temp `FileStore`, one category set and one saved filter. It also has `get(path)` / `post(path, json)` helpers that send the right `Host` and token.

- [ ] Step 1: tests `missing_or_wrong_token_is_unauthorized` (401 and code), `foreign_host_is_forbidden` (`Host: evil.example:PORT` with a valid token → 403; `localhost:PORT` → 200), `no_cors_headers`, `status_reports_counts`, `categories_listed`, `fields_for_category_include_global_fields`, `saved_filters_listed`, `unknown_route_is_json_404`.
- [ ] Step 2: `cargo test --test api` → FAIL.
- [ ] Step 3: implement.
- [ ] Step 4: PASS; whole `cargo test` green.
- [ ] Step 5: commit `feat(api): router, token and host checks, status and lists`.

### Task 2: Schematic search, details and previews

**Files:** Create `src/api/schematics.rs`; Test `tests/api.rs` (extend).

**Interfaces — Produces:**
- `GET /api/v1/schematics` with query parameters `search`, `category` (uuid or `none`), `compatibleWith` (a label known to `mcversion::data_version_of`, else 400), `favorite` (`true|false`), `savedFilter` (uuid; unknown → 404), `sort` (`name|category|author|mcVersion|volume|blockCount|createdAt|field:<uuid>`, default `name`), `desc` (`true|false`), `limit` (default 50, clamped 1..=500) and `offset` (default 0). Returns `{items, total, limit, offset}`, where `items` are `SchematicSummary`. With `savedFilter`, its definition is the base: `search` words are appended to the saved search, and the other given parameters replace the saved values.
- `POST /api/v1/schematics/query`, body `{filter: FilterDefinition, sort?: Sort, includeFields?: [uuid], limit?, offset?}`, the same response shape. `droppedConditions` is added when non-empty.
- `GET /api/v1/schematics/{id}` → `SchematicDetail` with `previewPngBase64` removed and `previewUrl` (`/api/v1/schematics/{id}/preview.png` or `null`) added. A bad uuid → 400; unknown → 404.
- `GET /api/v1/schematics/{id}/preview.png` → `image/png`, or 404.

- [ ] Step 1: tests `search_and_filters_narrow_results`, `compatible_with_unknown_label_is_bad_request`, `saved_filter_is_the_base`, `sort_by_name_desc`, `paging_clamps_and_reports_total`, `post_query_accepts_full_filter`, `detail_has_preview_url_not_base64`, `preview_png_or_404`, `bad_and_unknown_ids`.
- [ ] Step 2–4: fail, implement, pass.
- [ ] Step 5: commit `feat(api): schematic search, details and previews`.

### Task 3: Schemes, recolor plan and file download

**Files:** Create `src/api/recolor.rs`; Modify `src/recolor/mod.rs` (`scheme_by_key`, `download_name`), `src/library/mod.rs` (`read_original`), `src/commands.rs` (use the shared helpers); Test `tests/api.rs`, `tests/recolor_save.rs` (extend).

**Interfaces — Produces:**
- `recolor::SchemeLookupError { NotFound, Invalid(String), Db(DbError) }`; `recolor::scheme_by_key(key: &str, schemes: &impl SchemeRepository) -> Result<Scheme, SchemeLookupError>` for built-in keys and user UUIDs.
- `recolor::download_name(schematic_name: &str, scheme_name: &str) -> String`, matching the UI's `defaultRecolorName`.
- `library::read_original(store: &FileStore, repo: &impl SchematicRepository, id: Uuid) -> Result<Vec<u8>, ReadOriginalError { NotFound, Io(io::Error), Db(DbError) }>`.
- `GET /api/v1/schemes` → `[Scheme]`, built-ins first.
- `GET /api/v1/schematics/{id}/recolor?scheme=<key>` → `RecolorPlan`, respecting the farm's protected blocks. A missing `scheme` → 400; unknown → 404.
- `GET /api/v1/schematics/{id}/file[?scheme=<key>]` → `application/octet-stream` bytes. Without a scheme it's the stored original and the name is `original_filename`; with one, the recolored file and `download_name`. `Content-Disposition: attachment; filename="<ASCII, non-ASCII→_>"; filename*=UTF-8''<percent-encoded>`.

- [ ] Step 1: tests `download_name_matches_ui_rules` (the same cases as the TS `defaultRecolorName sanitizes`), `scheme_by_key_kinds`, `schemes_listed_builtins_first`, `recolor_plan_respects_protected`, `file_without_scheme_is_original_bytes` (byte-equal to the stored file), `file_with_scheme_is_recolored` (parse the bytes: no `smooth_stone`, some `gray_*`), `download_name_is_safe_and_utf8` (fixture `72k岩浆机v2`), `unknown_scheme_is_404_missing_scheme_is_400`.
- [ ] Step 2–4: fail, implement, pass; the Tauri commands now call the shared helpers and their tests still pass.
- [ ] Step 5: commit `feat(api): schemes, recolor plans and file downloads`.

### Task 4: Server lifecycle and connection file

**Files:** Create `src/api/server.rs`, `src/api/connection.rs`; Modify `src/lib.rs` (start in `setup`, stop on `RunEvent::Exit`); Test `tests/api_server.rs`.

**Interfaces — Produces:**
- `api::ConnectionInfo { api_version, base_url, port, token, app_version, pid, started_at }` (serde camelCase).
- `api::connection::write(dir: &Path, info: &ConnectionInfo) -> io::Result<PathBuf>` (temp file, then rename) and `api::connection::remove(dir: &Path)`.
- `api::new_token() -> String`, 64 hex characters (two `Uuid::new_v4().simple()`).
- `api::start(state: ApiState, connection_dir: PathBuf) -> io::Result<ApiHandle>` (async). It binds `127.0.0.1:0`, spawns `axum::serve` with graceful shutdown on a oneshot channel, and writes the file. `ApiHandle { info: ConnectionInfo, shutdown(self) }` sends the shutdown signal and removes the file.
- `lib.rs` changes:
  - `setup` builds `ApiState` from the same `Db`, then calls `tauri::async_runtime::block_on(api::start(..))` and stores the handle in `Mutex<Option<ApiHandle>>` managed state. If it fails to start, it logs to stderr and the app runs without the API.
  - Run with `.build(ctx)?.run(|app, e| if let RunEvent::Exit = e { take handle and shutdown })`.

- [ ] Step 1: tests `start_serves_over_tcp` (start on a temp dir, raw HTTP/1.1 `GET /api/v1/status` over `tokio::net::TcpStream` with token and host → `200` with `"apiVersion":1`; without the token → `401`), `connection_file_has_fields` (port matches, token is 64 hex, `baseUrl` ends with `/api/v1`, pid is this process), `connection_file_removed_on_shutdown` (and the port then refuses connections), `tokens_differ_between_starts`.
- [ ] Step 2–4: fail, implement, pass; `cargo build` clean.
- [ ] Step 5: commit `feat(api): start with the app, connection file`.

### Task 5: API documentation

**Files:** Create `docs/api.md`; Test `tests/api_docs.rs`.

**Interfaces — Produces:** `docs/api.md` covering:
- finding and reading the connection file, including the stale-file check (pid not running, or connection refused, means "not running");
- auth and errors;
- every endpoint, with parameters, a `curl` example, and a trimmed sample response;
- the version policy (new fields can appear; breaking changes go to `/api/v2`).

Each example request is a line in a fenced block starting `GET /api/v1/` or `POST /api/v1/`, with `{id}` and `{scheme}` placeholders.

- [ ] Step 1: test `every_documented_request_succeeds`. It reads `docs/api.md`, extracts each `GET`/`POST` line (with the POST body from the next fenced `json` block), substitutes `{id}` with a fixture id and `{scheme}` with `builtin:gray`, runs each through the harness, and expects 2xx. It also checks every route in the router is documented, by comparing against a `api::ROUTES` list.
- [ ] Step 2–4: fail, write the docs (and `api::ROUTES`), pass.
- [ ] Step 5: commit `docs: local API reference`.

### Task 6: Wrap-up

- [ ] `cargo test`, `npm test`, `cargo clippy --all-targets` (no new warnings), `npx tsc --noEmit`.
- [ ] By eye on a throwaway library (`SCHEMATIC_VAULT_DATA_DIR`): start the app, read `connection.json` from that folder, and with `curl` fetch `/status`, a search, a detail, a preview and a Gray download. Check the downloaded file parses and the original is unchanged. Close the app and check the file is gone.
- [ ] `CHANGELOG.md` `0.4.0 — Phase 4: Local API`; bump the version to 0.4.0 (`tauri.conf.json`, `Cargo.toml`, `package.json` + locks); add a Decisions line in `docs/project-spec.md`.
- [ ] Commit `docs: changelog and version for Phase 4`; final self-review; ledger.
