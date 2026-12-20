use axum::{Router, routing::post};

use crate::{
    AppState,
    routes::auth::{login::create_session, logout::close_session, register::register},
};

pub mod login;
pub mod logout;
pub mod register;

pub fn auth_route() -> Router<AppState> {
    Router::new()
        .route("/login", post(create_session))
        .route("/logout", post(close_session))
        .route("/register", post(register))
}
