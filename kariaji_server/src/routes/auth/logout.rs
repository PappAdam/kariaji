use axum::{Json, extract::State, http::StatusCode};
use axum_extra::extract::CookieJar;
use serde::Deserialize;
use utoipa::ToSchema;

use crate::{
    AppState,
    error::{ApiRes, to_500},
    extractors::auth_user::User,
    session::clear_session_cookie,
};

#[derive(Debug, Deserialize, ToSchema)]
pub enum LogoutFrom {
    /// Only the device the Logout was sent from
    This,
    /// All devices
    All,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct LogoutOption {
    pub from_device: LogoutFrom,
}

#[utoipa::path(
    post,
    path = "/auth/logout",
    tag = "Authentication",
    request_body = LogoutOption,
    responses(
        (status = 200, description = "Session closed successfully"),
        (status = 401, description = "Unauthorized (Invalid or missing session cookie)"),
        (status = 500, description = "Internal Database Error")
    ),
    security(
        ("cookie_auth" = [])
    ),
    description = "Invalidates user sessions. Use 'This' to sign out of the current device only, or 'All' to sign out of every device (global logout)."
)]
pub async fn close_session(
    State(state): State<AppState>,
    User(ctx): User,
    jar: CookieJar,
    Json(option): Json<LogoutOption>,
) -> ApiRes<(CookieJar, StatusCode)> {
    match option.from_device {
        LogoutFrom::This => {
            sqlx::query("DELETE FROM sessions WHERE token = $1")
                .bind(ctx.session_id)
                .execute(&state.db)
                .await
                .map_err(to_500)?;
        }
        LogoutFrom::All => {
            sqlx::query("DELETE FROM sessions WHERE user_id = $1")
                .bind(ctx.user.id)
                .execute(&state.db)
                .await
                .map_err(to_500)?;
        }
    }

    Ok((
        clear_session_cookie(jar, state.cookie_secure),
        StatusCode::OK,
    ))
}
