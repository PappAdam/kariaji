use axum::http::{HeaderValue, Method, header};
use tower_http::cors::CorsLayer;
use tracing::info;

#[cfg(debug_assertions)]
const DEFAULT_ALLOWED_ORIGINS: &[&str] = &[
    "http://localhost:4200",
    "http://127.0.0.1:4200",
    "http://localhost:3000",
];

#[cfg(not(debug_assertions))]
const DEFAULT_ALLOWED_ORIGINS: &[&str] = &[];

pub fn cors_layer() -> CorsLayer {
    let origins: Vec<HeaderValue> = match std::env::var("ALLOWED_ORIGINS") {
        Ok(val) if !val.trim().is_empty() => val
            .split(',')
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(|origin| {
                origin
                    .parse()
                    .expect("Invalid origin URL in ALLOWED_ORIGINS")
            })
            .collect(),
        _ => DEFAULT_ALLOWED_ORIGINS
            .iter()
            .map(|origin| origin.parse().expect("Invalid default origin URL"))
            .collect(),
    };

    info!(?origins, "Configuring CORS with allowed origins");

    CorsLayer::new()
        .allow_origin(origins)
        .allow_methods([
            Method::GET,
            Method::POST,
            Method::PUT,
            Method::DELETE,
            Method::PATCH,
        ])
        .allow_headers([header::CONTENT_TYPE, header::AUTHORIZATION])
        .allow_credentials(true)
}
