//! One line per request on stderr: method, path, status and duration.
//!
//! The path and query carry only account, folder and UID; tokens travel in
//! a header and are never logged, nor is message content.

use std::time::Instant;

use axum::extract::Request;
use axum::middleware::Next;
use axum::response::Response;

pub async fn log_request(request: Request, next: Next) -> Response {
    let started = Instant::now();
    let method = request.method().clone();
    let target = request
        .uri()
        .path_and_query()
        .map(|pq| pq.as_str().to_owned())
        .unwrap_or_default();
    let response = next.run(request).await;
    eprintln!(
        "{method} {target} {} {}ms",
        response.status().as_u16(),
        started.elapsed().as_millis()
    );
    response
}
