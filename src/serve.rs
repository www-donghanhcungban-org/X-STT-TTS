//! The network side: listen, and stop without cutting off running requests.

use std::io;
use std::net::SocketAddr;
use std::sync::Arc;
use std::time::Duration;

use axum::Router;
use tokio::net::TcpListener;
use tokio::signal::unix::{SignalKind, signal};
use tokio::sync::Notify;

use crate::config::Settings;

/// Serve until SIGTERM or SIGINT, then give running requests `drain_seconds` to finish.
pub fn run(router: Router, settings: &Settings) -> io::Result<()> {
    let runtime = tokio::runtime::Builder::new_multi_thread().enable_all().build()?;
    let drain = Duration::from_secs(settings.drain_seconds);
    let result = runtime.block_on(async {
        let mut terminate = signal(SignalKind::terminate())?;
        let mut interrupt = signal(SignalKind::interrupt())?;
        let listener = TcpListener::bind((settings.host.as_str(), settings.port)).await?;
        let stopped = Arc::new(Notify::new());
        let stopping = Arc::clone(&stopped);
        let stop = async move {
            tokio::select! {
                _ = terminate.recv() => {}
                _ = interrupt.recv() => {}
            }
            stopping.notify_one();
        };
        let service = router.into_make_service_with_connect_info::<SocketAddr>();
        let server = axum::serve(listener, service).with_graceful_shutdown(stop);
        let limit = async {
            stopped.notified().await;
            tokio::time::sleep(drain).await;
        };
        tokio::select! {
            result = server => result,
            () = limit => Ok(()),
        }
    });
    // Model calls run on blocking threads. Waiting for them here would ignore the limit.
    runtime.shutdown_background();
    result
}
