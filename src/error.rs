//! Errors returned to API clients.

use axum::Json;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use serde_json::json;

#[derive(Debug)]
pub enum ApiError {
    BadRequest(String),
    Unauthorized,
    NotFound(String),
    /// The message is larger than this server will load into memory.
    TooLarge(String),
    /// The IMAP server refused a command or the connection failed.
    Imap(String),
    Timeout,
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        let (status, message) = match self {
            Self::BadRequest(m) => (StatusCode::BAD_REQUEST, m),
            Self::Unauthorized => (
                StatusCode::UNAUTHORIZED,
                "missing or invalid bearer token".to_owned(),
            ),
            Self::NotFound(m) => (StatusCode::NOT_FOUND, m),
            Self::TooLarge(m) => (StatusCode::UNPROCESSABLE_ENTITY, m),
            Self::Imap(m) => (StatusCode::BAD_GATEWAY, m),
            Self::Timeout => (
                StatusCode::GATEWAY_TIMEOUT,
                "IMAP server did not answer in time".to_owned(),
            ),
        };
        if status.is_server_error() {
            eprintln!("error: {message}");
        }
        (status, Json(json!({ "error": message }))).into_response()
    }
}

impl From<async_imap::error::Error> for ApiError {
    fn from(error: async_imap::error::Error) -> Self {
        Self::Imap(format!("IMAP: {error}"))
    }
}

impl From<std::io::Error> for ApiError {
    fn from(error: std::io::Error) -> Self {
        Self::Imap(format!("IMAP connection: {error}"))
    }
}
