use axum::{
    Json, Router,
    extract::State,
    http::StatusCode,
    response::{IntoResponse, Response},
    routing::get,
};
use axum_extra::extract::CookieJar;
use serde::Serialize;

use crate::{
    AppState, db::DbUser, error::ApiRes, extractors::auth_user::OptionalUser,
    session::build_guest_cookie,
};

pub fn me_route() -> Router<AppState> {
    Router::new().route("/", get(get_me))
}

#[derive(Debug, Serialize, utoipa::ToSchema)]
pub struct ResponseUsersMe {
    pub user: DbUser,
}

#[utoipa::path(
    get,
    path = "/me",
    tag = "UserInfo",
    responses(
        (status = 200, description = "Returns the authenticated user info, or sets a guest session cookie", body = ResponseUsersMe)
    )
)]
pub async fn get_me(
    State(state): State<AppState>,
    jar: CookieJar,
    OptionalUser(ctx): OptionalUser,
) -> ApiRes<Response> {
    match ctx.user() {
        Some(user_ctx) => Ok(Json(ResponseUsersMe {
            user: user_ctx.user.clone(),
        })
        .into_response()),
        None => {
            let cookie = build_guest_cookie(ctx.session_id(), state.cookie_secure);
            Ok((jar.add(cookie), StatusCode::OK).into_response())
        }
    }
}
