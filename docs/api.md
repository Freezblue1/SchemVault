# Schematic Vault local API (v1)

The desktop app runs a small read-only web server while it's open, so the companion mod (or any
local tool) can browse the library and download schematics, recolored or not. This page is the
contract. A test in `app/src-tauri/tests/api_docs.rs` runs every request shown here against the
real router, so the examples stay correct.

## Finding the app

The app writes `connection.json` when it starts and removes it when it closes:

- Windows: `%APPDATA%\com.schematicvault.app\connection.json`
- (macOS: `~/Library/Application Support/com.schematicvault.app/connection.json`; Linux:
  `~/.config/com.schematicvault.app/connection.json`)

The API can be turned off in the app's Settings ("Let the companion mod connect to this app"). Turning it off
stops the server and removes the file; turning it on again starts a new server with a new port and token.

```json
{
  "apiVersion": 1,
  "baseUrl": "http://127.0.0.1:51234/api/v1",
  "port": 51234,
  "token": "3f9c…64 hex characters…",
  "appVersion": "0.4.0",
  "pid": 12345,
  "startedAt": "2026-12-01T10:00:00Z"
}
```

- Read the file fresh each time you connect: the port and token change on every launch.
- **The app isn't running** if the file is missing, if no process with `pid` is running, or if
  connecting to `port` is refused. A file can be left behind if the app crashed; these checks
  catch that. Show the player a clear message instead of an error.
- `apiVersion` is the highest API version the app speaks. This page describes version 1.

## Requests

- Base URL: `baseUrl` from the file. The server only listens on `127.0.0.1`.
- Every request needs `Authorization: Bearer <token>`. Without it, or with a wrong token: `401`.
- The `Host` header must be `127.0.0.1:<port>` or `localhost:<port>` (any normal HTTP client sends
  this). Anything else gets `403`. This keeps web pages in a browser from reaching the API.
- Responses are JSON with camelCase names, except previews (`image/png`) and files
  (`application/octet-stream`).
- Errors look like this, with `code` one of `unauthorized`, `forbidden`, `not_found`,
  `bad_request` or `internal`:

```json
{ "error": { "code": "not_found", "message": "no schematic with that id" } }
```

Example with curl (PowerShell, reading the connection file):

```powershell
$c = Get-Content "$env:APPDATA\com.schematicvault.app\connection.json" | ConvertFrom-Json
curl.exe -H "Authorization: Bearer $($c.token)" "$($c.baseUrl)/status"
```

## Endpoints

### Status

```http
GET /api/v1/status
```

```json
{ "app": "Schematic Vault", "appVersion": "0.4.0", "apiVersion": 1, "schematicCount": 128 }
```

### Categories

```http
GET /api/v1/categories
```

```json
[{ "id": "00000000-0000-4000-8000-000000000001", "name": "Farm", "sortOrder": 1, "schematicCount": 42 }]
```

### Fields

The fields of a category plus the fields that apply to every category. Without `category`, only
the latter.

```http
GET /api/v1/fields?category={category}
```

```json
[{ "id": "…", "categoryId": "…", "name": "Difficulty", "kind": "number", "sortOrder": 3,
   "config": { "min": 1, "max": 5, "step": 1 }, "options": [] }]
```

`kind` is one of `text`, `number`, `number_range`, `boolean`, `single_choice`, `tags`,
`items_with_rates` and `version_range`. Choice and tag fields list their `options`
(`id`, `label`, `color`, `iconItem`).

```http
GET /api/v1/fields
```

### Saved filters

The player's saved filters. Use one with `savedFilter` below.

```http
GET /api/v1/saved-filters
```

```json
[{ "id": "…", "name": "Iron farms", "definition": { "category": "…", "search": "iron", "…": "…" }, "sortOrder": 1 }]
```

### Search schematics

```http
GET /api/v1/schematics?compatibleWith=1.21&limit=20
```

| Parameter | Meaning |
|---|---|
| `search` | Words that must all appear in the name, author, description, notes, tags or output items. |
| `category` | A category id, or `none` for schematics without a category. |
| `compatibleWith` | A Minecraft version label like `1.21.4`, `1.21.x` or `26.3`. Matches farms whose supported versions include it; without that field, farms made in that version or older. An unknown label → `400`. |
| `favorite` | `true` or `false`. |
| `savedFilter` | A saved filter's id, used as the starting point. `search` words are added to its search; the other parameters given here **replace** its values. Unknown id → `404`. |
| `sort` | `name` (default), `category`, `author`, `mcVersion`, `volume`, `blockCount`, `createdAt`, or `field:<fieldId>`. |
| `desc` | `true` for descending. |
| `limit` | Page size, default 50, clamped to 1–500. |
| `offset` | How many to skip, default 0. Past the end gives an empty page. |

```json
{
  "items": [{ "id": "…", "name": "Iron Farm", "author": "…", "mcVersion": "1.21", "size": [99, 138, 173],
              "blockCount": 84400, "hasPreview": false, "createdAt": "…", "categoryId": "…",
              "categoryName": "Farm", "favorite": true, "fieldValues": [], "partCount": 1 }],
  "total": 37, "limit": 20, "offset": 0
}
```

More examples:

```http
GET /api/v1/schematics?search=iron&category={category}&sort=name&desc=true
GET /api/v1/schematics?savedFilter={savedFilter}&search=gold
GET /api/v1/schematics?category=none&favorite=true&offset=50
```

### Search with the full filter format

The same filter format the app saves, for everything the query parameters can't express (field
conditions, size ranges). Send `includeFields` to get those fields' values in each item's
`fieldValues`.

```http
POST /api/v1/schematics/query
```

```json
{
  "filter": { "category": "{category}", "search": "", "compatibleWith": "1.21" },
  "sort": { "key": "name", "desc": false },
  "includeFields": [],
  "limit": 20,
  "offset": 0
}
```

The response is the same as `GET /schematics`, plus `droppedConditions` (field ids) when a
condition referred to a field that has since been deleted. Unknown body fields → `400`.

### One schematic

```http
GET /api/v1/schematics/{id}
```

```json
{
  "id": "…", "name": "Iron Farm", "author": "…", "description": "", "notes": "", "sourceUrl": "",
  "mcVersion": "1.21", "mcDataVersion": 3953, "size": [99, 138, 173], "blockCount": 84400,
  "regionCount": 1, "originalFilename": "Iron Farm.litematic", "categoryId": "…", "categoryName": "Farm",
  "favorite": true, "materials": [{ "itemId": "minecraft:hopper", "count": 40 }],
  "fieldValues": [{ "fieldId": "…", "value": { "kind": "number", "value": 3 } }],
  "parts": [{ "id": "…", "name": "Iron Farm", "sortOrder": 0, "mcVersion": "1.21", "mcDataVersion": 3953,
              "size": [99, 138, 173], "blockCount": 84400, "regionCount": 1,
              "originalFilename": "Iron Farm.litematic" }],
  "partCount": 1,
  "previewUrl": null
}
```

`previewUrl` is a path under the same server when the schematic has a preview.

A farm can have several **parts**, one file each (for example one per dimension). `parts` lists
them in order. The farm's `size`, `mcVersion` and preview come from the first part; `blockCount`,
`regionCount` and `materials` are totals over all parts. List items carry `partCount`.

### Preview image

```http
GET /api/v1/schematics/{id}/preview.png
```

`image/png`, or `404` when the schematic has no preview.

### Color schemes

The 16 built-in colors (keys `builtin:white` … `builtin:black`), then "Dirt cheap" (`builtin:cobblestone`,
which turns the stone blocks into cobblestone and leaves glass alone), then the player's own schemes
(keys are ids).

```http
GET /api/v1/schemes
```

```json
[{ "key": "builtin:gray", "name": "Gray", "builtin": true,
   "lines": [{ "source": "glass", "target": "gray_stained_glass", "fallback": null }] }]
```

### Recolor plan

What a scheme would change in one schematic, with warnings, before the download. Blocks the player
marked "keep for this farm" are respected.

```http
GET /api/v1/schematics/{id}/recolor?scheme={scheme}
```

```json
{
  "tableVersion": "1.21",
  "tableNote": null,
  "changes": [
    { "source": "smooth_stone", "count": 120, "outcome": { "kind": "replaced", "target": "gray_concrete" },
      "warnings": [{ "kind": "changes", "what": "blastResistance", "from": "6", "to": "1.8" }] },
    { "source": "stone_brick_wall", "count": 0, "outcome": { "kind": "notPresent" }, "warnings": [] }
  ],
  "before": { "minecraft:smooth_stone": 120 },
  "after": { "minecraft:gray_concrete": 120 }
}
```

`outcome.kind` is `replaced`, `fallback` (the scheme's fallback block was used because the target
doesn't exist in the file's version), `keptMissing`, `protected` or `notPresent`. `tableNote` is
`unknownVersion`, `olderThanTables` or `null`. A missing `scheme` → `400`; unknown → `404`. For a
multi-part farm the plan covers every part: counts and material lists are summed.

### Download the file

```http
GET /api/v1/schematics/{id}/file
GET /api/v1/schematics/{id}/file?scheme={scheme}
GET /api/v1/schematics/{id}/file?part={part}&scheme={scheme}
```

The `.litematic` bytes of one part: the one named by `part` (a part id from `parts`), or the first
part without it. A part that isn't in this schematic → `404`. Without `scheme`, the file exactly as
imported; with `scheme`, recolored (kept blocks respected).

Names: a one-part farm's file is named after its original file, or like
`Iron Farm (Gray).litematic` when recolored. A part of a multi-part farm is named
`Gold Farm - Nether.litematic`, or `Gold Farm - Nether (Gray).litematic` when recolored. The name is in `Content-Disposition`, both as an ASCII `filename`
and as the exact UTF-8 `filename*`:

```text
Content-Disposition: attachment; filename="72k___v2 (Gray).litematic"; filename*=UTF-8''72k%E5%B2%A9%E6%B5%86%E6%9C%BAv2%20%28Gray%29%2Elitematic
```

The library's own file is never changed.

## Versioning

- Version 1 can gain new endpoints and new fields in responses; clients should ignore fields they
  don't know.
- Anything that would break a version 1 client (removed or renamed fields, changed meanings) goes
  to `/api/v2`, and `apiVersion` in the connection file goes up.
- Nothing in a response depends on the server being local (ids are the library's own), so a hosted
  server could implement the same contract later.
