use std::sync::atomic::{AtomicBool, Ordering};

use axum::{Json, Router, extract::State, response::Response, routing::get};
use axum_extra::extract::CookieJar;

use crate::{AppState, error::ApiRes, extractors::auth_user::OptionalUser};

pub fn status_route() -> Router<AppState> {
    Router::new().route("/", get(get_status))
}

pub async fn get_status(State(state): State<AppState>) -> ApiRes<Json<bool>> {
    Ok(Json(state.state.load(Ordering::Relaxed)))
}
