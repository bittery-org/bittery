//! The program that a browser starts for the extension. It passes messages between the two and
//! understands none of them. The host is a trusted part of Desktop (ADR 0004).
//!
//! It waits for the app if that does not run yet, and ends with either side. So the extension knows from
//! the end of this program that the app is gone, and starts the next one.

#[path = "browsers/endpoint.rs"]
mod endpoint;
#[path = "browsers/extension.rs"]
mod extension;
#[path = "browsers/frames.rs"]
mod frames;
#[path = "browsers/peer.rs"]
mod peer;

use std::{io, time::Duration};
use tokio::io::{AsyncRead, AsyncWrite};

const LOOK_AGAIN: Duration = Duration::from_secs(1);

/// Passes everything on until one side ends.
async fn pass_on(
    from: &mut (impl AsyncRead + Unpin),
    to: &mut (impl AsyncWrite + Unpin),
    most: usize,
) -> io::Result<()> {
    loop {
        let message = frames::read(from, most).await?;
        frames::write(to, &message).await?;
    }
}

async fn serve(origin: &str) -> io::Result<()> {
    let own = std::fs::canonicalize(std::env::current_exe()?)?;
    let app = async {
        loop {
            if let Ok(app) = endpoint::connect(&own).await {
                return app;
            }
            tokio::time::sleep(LOOK_AGAIN).await;
        }
    };
    let (mut browser, mut to_browser) = (tokio::io::stdin(), tokio::io::stdout());
    // The extension says nothing before the app does, so all that can come is the end.
    let app = tokio::select! {
        app = app => app,
        _ = frames::read(&mut browser, frames::MOST_FROM_BROWSER) => return Ok(()),
    };
    let (mut from_app, mut to_app) = tokio::io::split(app);
    // Only this program knows from the browser who it was started for, and by whom.
    let program = peer::parent().map(|program| program.display().to_string());
    let greeting = format!("{origin}\n{}", program.unwrap_or_default());
    frames::write(&mut to_app, greeting.as_bytes()).await?;
    tokio::select! {
        ended = pass_on(&mut browser, &mut to_app, frames::MOST_FROM_BROWSER) => ended,
        ended = pass_on(&mut from_app, &mut to_browser, frames::MOST_FROM_APP) => ended,
    }
}

#[tokio::main(flavor = "current_thread")]
async fn main() {
    let origin = std::env::args().nth(1).unwrap_or_default();
    if !extension::is_origin(&origin) {
        std::process::exit(1);
    }
    let _ = serve(&origin).await;
    // A read of the standard input cannot be called back, so nobody waits for it.
    std::process::exit(0);
}
