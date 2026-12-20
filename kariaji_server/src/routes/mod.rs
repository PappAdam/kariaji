use axum::{Json, Router, http::StatusCode, routing::get};
use serde::Serialize;

use crate::{
    AppState,
    routes::{
        admins::admin_route, auth::auth_route, me::me_route, recovery::recovery_route,
        status::status_route,
    },
};

pub mod admins;
pub mod auth;
pub mod me;
pub mod recovery;
pub mod status;

#[derive(Serialize, utoipa::ToSchema)]
pub struct HealthResponse {
    pub status: &'static str,
}

#[utoipa::path(
    get,
    path = "/health",
    tag = "Health",
    responses(
        (status = 200, description = "Service is healthy", body = HealthResponse)
    )
)]
pub async fn health_check() -> (StatusCode, Json<HealthResponse>) {
    (StatusCode::OK, Json(HealthResponse { status: "ok" }))
}

pub fn routers() -> Router<AppState> {
    Router::new()
        .route("/health", get(health_check))
        .nest("/me", me_route())
        .nest("/auth", auth_route())
        .nest("/admins", admin_route())
        .nest("/recovery", recovery_route())
        .nest("/status", status_route())
}
