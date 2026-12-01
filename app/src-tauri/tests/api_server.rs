mod common;

use common::api::Harness;
use schematic_vault_lib::api::{start, CONNECTION_FILE};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;

async fn raw_get(port: u16, path: &str, token: Option<&str>) -> String {
    let mut s = TcpStream::connect(("127.0.0.1", port)).await.unwrap();
    let auth = token.map(|t| format!("Authorization: Bearer {t}\r\n")).unwrap_or_default();
    let req = format!("GET {path} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\n{auth}Connection: close\r\n\r\n");
    s.write_all(req.as_bytes()).await.unwrap();
    let mut out = Vec::new();
    s.read_to_end(&mut out).await.unwrap();
    String::from_utf8_lossy(&out).into_owned()
}

#[tokio::test(flavor = "multi_thread")]
async fn start_serves_over_tcp() {
    let h = Harness::new();
    let dir = tempfile::tempdir().unwrap();
    let api = start(h.state.clone(), dir.path().to_path_buf()).await.unwrap();
    let port = api.info.port;
    let ok = raw_get(port, "/api/v1/status", Some(&api.info.token)).await;
    assert!(ok.starts_with("HTTP/1.1 200"), "{ok}");
    assert!(ok.contains("\"apiVersion\":1"), "{ok}");
    let refused = raw_get(port, "/api/v1/status", None).await;
    assert!(refused.starts_with("HTTP/1.1 401"), "{refused}");
    api.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn connection_file_has_fields() {
    let h = Harness::new();
    let dir = tempfile::tempdir().unwrap();
    let api = start(h.state.clone(), dir.path().to_path_buf()).await.unwrap();
    let j: serde_json::Value = serde_json::from_slice(&std::fs::read(dir.path().join(CONNECTION_FILE)).unwrap()).unwrap();
    assert_eq!(j["apiVersion"], 1);
    assert_eq!(j["port"], api.info.port);
    assert_eq!(j["baseUrl"], format!("http://127.0.0.1:{}/api/v1", api.info.port));
    let token = j["token"].as_str().unwrap();
    assert_eq!(token.len(), 64);
    assert!(token.bytes().all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase()));
    assert_eq!(token, api.info.token);
    assert_eq!(j["pid"], std::process::id());
    assert_eq!(j["appVersion"], "9.9.9");
    assert!(j["startedAt"].as_str().unwrap().contains('T'));
    // No temp file is left behind.
    assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 1);
    api.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn connection_file_removed_on_shutdown() {
    let h = Harness::new();
    let dir = tempfile::tempdir().unwrap();
    let api = start(h.state.clone(), dir.path().to_path_buf()).await.unwrap();
    let port = api.info.port;
    assert!(dir.path().join(CONNECTION_FILE).exists());
    api.stop().await;
    assert!(!dir.path().join(CONNECTION_FILE).exists());
    assert!(TcpStream::connect(("127.0.0.1", port)).await.is_err(), "the port should refuse connections after stop");
}

#[tokio::test(flavor = "multi_thread")]
async fn tokens_differ_between_starts() {
    let h = Harness::new();
    let (a, b) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let one = start(h.state.clone(), a.path().to_path_buf()).await.unwrap();
    let two = start(h.state.clone(), b.path().to_path_buf()).await.unwrap();
    assert_ne!(one.info.token, two.info.token);
    assert_ne!(one.info.port, two.info.port);
    one.stop().await;
    two.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn api_toggle_restarts_server() {
    use schematic_vault_lib::api::ApiControl;
    let h = Harness::new();
    let dir = tempfile::tempdir().unwrap();
    let control = ApiControl::new(h.state.clone(), dir.path().to_path_buf());
    assert!(control.info().await.is_none());

    control.start().await.unwrap();
    let first = control.info().await.unwrap();
    assert!(dir.path().join(CONNECTION_FILE).exists());
    // Starting again while running keeps the same server.
    control.start().await.unwrap();
    assert_eq!(control.info().await.unwrap().token, first.token);

    control.stop().await;
    assert!(control.info().await.is_none());
    assert!(!dir.path().join(CONNECTION_FILE).exists());
    assert!(TcpStream::connect(("127.0.0.1", first.port)).await.is_err(), "port still open");

    control.start().await.unwrap();
    let second = control.info().await.unwrap();
    assert_ne!(second.token, first.token);
    let ok = raw_get(second.port, "/api/v1/status", Some(&second.token)).await;
    assert!(ok.starts_with("HTTP/1.1 200"), "{ok}");
    control.shutdown_now();
    assert!(!dir.path().join(CONNECTION_FILE).exists());
}
