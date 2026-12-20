use axum_extra::extract::{
    CookieJar,
    cookie::{Cookie, Expiration, SameSite},
};
use sqlx::PgPool;
use time::{Duration, OffsetDateTime};
use uuid::Uuid;

use crate::error::{ApiRes, to_500};

pub const SESSION_COOKIE_NAME: &str = "session_id";
pub const SESSION_DURATION_DAYS: i64 = 7;

/// Deletes any existing session referenced by the request's `session_id` cookie,
/// enforces the per-user active session limit, creates a new session row, and
/// attaches the updated `session_id` cookie to the jar.
pub async fn create_user_session(
    db: &PgPool,
    jar: CookieJar,
    user_id: i64,
    cookie_secure: bool,
) -> ApiRes<CookieJar> {
    revoke_cookie_session(db, &jar).await;

    let session_token = Uuid::new_v4();

    sqlx::query(
        r#"
        WITH old_sessions AS (
            SELECT token
            FROM sessions
            WHERE user_id = $2
            ORDER BY created_at DESC
            OFFSET 4
        ),
        delete_operation AS (
            DELETE FROM sessions
            WHERE token IN (SELECT token FROM old_sessions)
        )
        INSERT INTO sessions (token, user_id, expires_at)
        VALUES ($1, $2, NOW() + INTERVAL '7 days')
        "#,
    )
    .bind(session_token)
    .bind(user_id)
    .execute(db)
    .await
    .map_err(to_500)?;

    Ok(jar.add(build_session_cookie(
        session_token,
        Some(OffsetDateTime::now_utc() + Duration::days(SESSION_DURATION_DAYS)),
        cookie_secure,
    )))
}

/// Builds a guest `session_id` cookie with no explicit expiration (session cookie).
pub fn build_guest_cookie(session_token: Uuid, cookie_secure: bool) -> Cookie<'static> {
    build_session_cookie(session_token, None, cookie_secure)
}

/// Clears the `session_id` cookie on the client.
pub fn clear_session_cookie(jar: CookieJar, cookie_secure: bool) -> CookieJar {
    let mut cookie = Cookie::from(SESSION_COOKIE_NAME);
    cookie.set_path("/");
    cookie.set_http_only(true);
    cookie.set_same_site(SameSite::Strict);
    cookie.set_secure(cookie_secure);
    jar.remove(cookie)
}

async fn revoke_cookie_session(db: &PgPool, jar: &CookieJar) {
    if let Some(cookie) = jar.get(SESSION_COOKIE_NAME) {
        match Uuid::parse_str(cookie.value()) {
            Ok(token) => {
                if let Err(err) = sqlx::query("DELETE FROM sessions WHERE token = $1")
                    .bind(token)
                    .execute(db)
                    .await
                {
                    tracing::warn!("Failed to delete superseded session {}: {}", token, err);
                }
            }
            Err(err) => {
                tracing::warn!("Error while parsing session uuid: {:?}", err);
            }
        }
    }
}

fn build_session_cookie(
    session_token: Uuid,
    expires: Option<OffsetDateTime>,
    cookie_secure: bool,
) -> Cookie<'static> {
    let mut cookie = Cookie::new(SESSION_COOKIE_NAME, session_token.to_string());
    cookie.set_same_site(SameSite::Strict);
    cookie.set_http_only(true);
    cookie.set_secure(cookie_secure);
    cookie.set_path("/");
    if let Some(expires_at) = expires {
        cookie.set_expires(Expiration::DateTime(expires_at));
    }
    cookie
}
