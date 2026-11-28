//! `icon://` and `preview://` addresses, so `<img>` tags in the window can load item icons from
//! the game jar and schematic previews from the database on demand.

use tauri::http::{header, Request, Response, StatusCode};
use tauri::{Manager, Runtime, UriSchemeContext, UriSchemeResponder};
use uuid::Uuid;

use crate::commands::AppState;
use crate::db::SchematicRepository;

/// The key in an address path: leading `/` removed, percent-escapes decoded
/// (`/minecraft%3Airon_ingot` → `minecraft:iron_ingot`). Invalid UTF-8 becomes U+FFFD.
pub fn path_key(uri_path: &str) -> String {
    let p = uri_path.strip_prefix('/').unwrap_or(uri_path);
    percent_encoding::percent_decode_str(p).decode_utf8_lossy().into_owned()
}

fn png_response(png: Option<Vec<u8>>) -> Response<Vec<u8>> {
    let builder = Response::builder();
    let res = match png {
        Some(bytes) => builder
            .status(StatusCode::OK)
            .header(header::CONTENT_TYPE, "image/png")
            .header(header::CACHE_CONTROL, "max-age=86400")
            .body(bytes),
        None => builder.status(StatusCode::NOT_FOUND).body(Vec::new()),
    };
    res.unwrap_or_else(|_| Response::new(Vec::new()))
}

/// `icon://<item id>`: the item's inventory icon from the game jar.
pub fn icon<R: Runtime>(ctx: UriSchemeContext<'_, R>, req: Request<Vec<u8>>, responder: UriSchemeResponder) {
    let app = ctx.app_handle().clone();
    let key = path_key(req.uri().path());
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<AppState>();
        // Icons shown right at startup would otherwise miss while the game jar is still loading.
        state.items.wait_ready(std::time::Duration::from_secs(15));
        let png = state.items.read().icon_png(&key);
        responder.respond(png_response(png));
    });
}

/// `preview://<schematic id>`: the preview image stored at import.
pub fn preview<R: Runtime>(ctx: UriSchemeContext<'_, R>, req: Request<Vec<u8>>, responder: UriSchemeResponder) {
    let app = ctx.app_handle().clone();
    let key = path_key(req.uri().path());
    tauri::async_runtime::spawn_blocking(move || {
        let png = Uuid::parse_str(&key)
            .ok()
            .and_then(|id| app.state::<AppState>().repo.preview_png(id).ok().flatten());
        responder.respond(png_response(png));
    });
}

#[cfg(test)]
mod tests {
    use super::path_key;

    #[test]
    fn path_key_decodes_namespace_colon() {
        assert_eq!(path_key("/minecraft%3Airon_ingot"), "minecraft:iron_ingot");
    }

    #[test]
    fn path_key_without_leading_slash() {
        assert_eq!(path_key("minecraft%3Astone"), "minecraft:stone");
        assert_eq!(path_key("/0b8f2c1e-1111-4222-8333-444455556666"), "0b8f2c1e-1111-4222-8333-444455556666");
    }

    #[test]
    fn path_key_decodes_spaces_and_unicode() {
        assert_eq!(path_key("/a%20b%C3%A9"), "a bé");
        // Invalid UTF-8 doesn't panic.
        assert_eq!(path_key("/%FF"), "\u{FFFD}");
    }
}
