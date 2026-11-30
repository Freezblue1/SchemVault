# Phase 4 — Local API: design

Status: approved by the user, 2026-12-01. Brief: `docs/project-spec.md` ("Architecture: Local API", Phase 4).

## Intent

A small web server inside the app, so the companion mod (Phase 5) can browse the library and download farms, recolored or not, while the user plays. It answers only on this computer, requires a secret token, and writes its address and token to a file the mod reads. It's designed so a hosted server could replace it later without changing the mod.

## Goals

- REST API under `/api/v1/`, JSON in camelCase, read-only.
- Token auth, localhost only, connection file, documented in `docs/api.md`.
- Everything the Phase 5 screen needs: search with the main filters ("compatible with this game version" included), categories, saved filters, details, preview, color schemes with recolor warnings, and the file download.

## Non-goals

- No writes from the mod (favorites, import) in v1. These can be added later as new endpoints.
- No access from other machines, no HTTPS, no accounts.
- No UI in the app for the API (settings come in Phase 6).

## Approaches

1. **axum server on the app's existing tokio runtime (chosen).** It shares the same repositories as the window, so there's no second database connection or process. Tauri already ships tokio and hyper, so axum adds little.
2. A separate helper process. Rejected: two processes to start, stop and keep in sync, for no gain.
3. Tauri's custom URI schemes. Rejected: the game can't reach them; they exist only inside the app's webview.

## Server

- Starts when the app starts and stops when it exits. Binds `127.0.0.1:0`, so Windows picks a free port on each launch.
- **Token:** 64 hex characters, new on each launch. Every request needs `Authorization: Bearer <token>`, otherwise `401`.
- **Host check:** requests whose `Host` header isn't `127.0.0.1:<port>` or `localhost:<port>` get `403`. Together with no CORS headers, this keeps web pages in a browser out (DNS rebinding).
- **Errors:** `{"error": {"code": "not_found", "message": "…"}}`, with codes `unauthorized`, `forbidden`, `not_found`, `bad_request` and `internal`.

## Connection file

`<app config dir>\connection.json`, i.e. `%APPDATA%\com.schematicvault.app\connection.json` (next to `vault.db`):

```json
{ "apiVersion": 1, "baseUrl": "http://127.0.0.1:51234/api/v1", "port": 51234,
  "token": "…64 hex…", "appVersion": "0.4.0", "pid": 12345, "startedAt": "2026-12-01T10:00:00Z" }
```

- Written atomically (temp file, then rename) after the server is listening; removed on normal exit.
- With `SCHEMATIC_VAULT_DATA_DIR` set, it's written in that folder instead, so test runs never replace the real app's file.
- The mod treats "file missing" or "connection refused" as "Schematic Vault isn't running".

## Endpoints (all `GET` unless noted)

| Path | Returns |
|---|---|
| `/status` | `{ app, appVersion, apiVersion, schematicCount }` |
| `/categories` | categories with schematic counts |
| `/fields?category=<id>` | fields for that category, plus fields that apply to every category |
| `/saved-filters` | the user's saved filters |
| `/schematics?search=&category=&compatibleWith=&favorite=&savedFilter=&sort=&desc=&limit=&offset=` | `{ items, total, limit, offset }`. `category` takes an id or `none`; `compatibleWith` a version label like `1.21.4`; `savedFilter` applies a saved filter, with the other parameters narrowing it further. Default sort is by name; `limit` defaults to 50, max 500. |
| `POST /schematics/query` | body `{ filter, sort, includeFields, limit, offset }` with the app's own filter format, for full filtering |
| `/schematics/{id}` | detail without the embedded image (`previewUrl` instead) |
| `/schematics/{id}/preview.png` | the preview image, or `404` |
| `/schemes` | built-in and user color schemes |
| `/schematics/{id}/recolor?scheme=<key>` | the recolor plan: changes, warnings, before/after materials |
| `/schematics/{id}/file?scheme=<key>` | the `.litematic` bytes, recolored if `scheme` is given (respecting the farm's kept blocks), with `Content-Disposition: attachment; filename="<Name> (<Scheme>).litematic"` (UTF-8 `filename*` as well) |

Version labels are those the app already uses (`1.21.4`, `1.21.x`, `26.3`). An unknown label gives `400`.

## Built for a hosted server later

Versioned paths, no session state, ids are the same UUIDs as in the database, and nothing in a response depends on being local except `baseUrl` in the connection file.

## Testing

- Every endpoint is exercised in-process through the router (no network), with token, host and error cases.
- One test binds a real server on `127.0.0.1` and makes a request over TCP.
- Connection file: written with the right fields after start, removed on shutdown, and never written into the real config folder by tests.
- `docs/api.md` examples are checked against the router in a test, so the docs can't drift.

## Left to the builder

Exact JSON field order, log messages, and the shutdown hook used to remove the file.
