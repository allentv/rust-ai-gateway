use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use rust_embed::Embed;

#[derive(Embed)]
#[folder = "src/ui/dist/"]
struct Asset;

/// Serve the main playground page at /ui
pub async fn serve_ui() -> impl IntoResponse {
    serve_path("")
}

/// Serve static assets under /ui/*
pub async fn serve_ui_path(axum::extract::Path(path): axum::extract::Path<String>) -> impl IntoResponse {
    serve_path(&path)
}

fn serve_path(path: &str) -> Response {
    let path = if path.is_empty() { "index.html" } else { path };
    match Asset::get(path) {
        Some(content) => {
            let mime = mime_guess::from_path(path).first_or_octet_stream();
            (
                StatusCode::OK,
                [("content-type", mime.as_ref())],
                content.data.to_vec(),
            )
                .into_response()
        }
        None => {
            // SPA fallback: serve index.html for any unknown path
            if let Some(content) = Asset::get("index.html") {
                let mime = mime_guess::from_path("index.html").first_or_octet_stream();
                (
                    StatusCode::OK,
                    [("content-type", mime.as_ref())],
                    content.data.to_vec(),
                )
                    .into_response()
            } else {
                StatusCode::NOT_FOUND.into_response()
            }
        }
    }
}
