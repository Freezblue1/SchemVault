//! Starting and stopping the server.

use std::io;
use std::path::PathBuf;
use std::time::Duration;

use tokio::net::TcpListener;
use tokio::sync::oneshot;
use tokio::task::JoinHandle;
use uuid::Uuid;

use super::connection::{self, ConnectionInfo};
use super::{router, ApiState, API_VERSION};

/// 64 lowercase hex characters from two random v4 UUIDs (about 244 random bits).
pub fn new_token() -> String {
    format!("{}{}", Uuid::new_v4().simple(), Uuid::new_v4().simple())
}

/// A running server. Stop it with [`ApiHandle::shutdown`] (from sync code, e.g. the app's exit
/// event) or [`ApiHandle::stop`] (which also waits for it to finish).
pub struct ApiHandle {
    pub info: ConnectionInfo,
    dir: PathBuf,
    signal: Option<oneshot::Sender<()>>,
    task: JoinHandle<()>,
}

impl ApiHandle {
    /// Tells the server to stop and removes the connection file.
    pub fn shutdown(mut self) {
        self.signal_stop();
    }

    /// Like `shutdown`, then waits (up to 2 s) until the port is closed.
    pub async fn stop(mut self) {
        self.signal_stop();
        let task = std::mem::replace(&mut self.task, tokio::spawn(async {}));
        let _ = tokio::time::timeout(Duration::from_secs(2), task).await;
    }

    fn signal_stop(&mut self) {
        connection::remove(&self.dir);
        if let Some(tx) = self.signal.take() {
            let _ = tx.send(());
        }
    }
}

/// Binds `127.0.0.1` on a port the OS picks, serves the API with a new token, and writes the
/// connection file into `connection_dir`. Must be called inside a tokio runtime.
pub async fn start(state: ApiState, connection_dir: PathBuf) -> io::Result<ApiHandle> {
    let listener = TcpListener::bind(("127.0.0.1", 0)).await?;
    let port = listener.local_addr()?.port();
    let token = new_token();
    let app = router(state.clone(), token.clone(), port);
    let (tx, rx) = oneshot::channel::<()>();
    let task = tokio::spawn(async move {
        let _ = axum::serve(listener, app)
            .with_graceful_shutdown(async {
                let _ = rx.await;
            })
            .await;
    });
    let info = ConnectionInfo {
        api_version: API_VERSION,
        base_url: format!("http://127.0.0.1:{port}/api/v1"),
        port,
        token,
        app_version: state.app_version.clone(),
        pid: std::process::id(),
        started_at: chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, true),
    };
    if let Err(e) = connection::write(&connection_dir, &info) {
        let _ = tx.send(());
        return Err(e);
    }
    Ok(ApiHandle { info, dir: connection_dir, signal: Some(tx), task })
}
