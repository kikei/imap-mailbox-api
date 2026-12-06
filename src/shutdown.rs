//! Graceful shutdown on SIGTERM (sent when a container is stopped) or
//! Ctrl-C.
//!
//! As PID 1 in a container, the process gets no default SIGTERM handler,
//! so it must handle the signal itself.

use std::future::Future;

use tokio::signal::unix::{SignalKind, signal};

/// Registers the handlers now and resolves when a signal arrives.
pub fn on_signal() -> std::io::Result<impl Future<Output = ()>> {
    let mut terminate = signal(SignalKind::terminate())?;
    Ok(async move {
        tokio::select! {
            _ = terminate.recv() => {}
            _ = tokio::signal::ctrl_c() => {}
        }
        eprintln!("shutting down");
    })
}
