use std::{ops::Deref, sync::Arc};

use axum::{Json, RequestPartsExt, extract::FromRequestParts, http::StatusCode};
use axum_extra::extract::CookieJar;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::{
    AppState,
    db::DbUser,
    error::{
        ApiErrorResponse,
        auth::{
            SessionTokenExpired, SessionTokenFormatInvalid, SessionTokenMissing, UserNotAuthorized,
        },
        to_500,
    },
    session::SESSION_COOKIE_NAME,
};

#[derive(Debug, Serialize, Deserialize)]
pub struct UserContext {
    pub user: DbUser,
    pub session_id: Uuid,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct GuestContext {
    pub session_id: Uuid,
}

#[derive(Debug, Clone)]
pub enum OptionalContext {
    User(Arc<UserContext>),
    Guest(GuestContext),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct User(pub Arc<UserContext>);

pub struct OptionalUser(pub OptionalContext);

impl OptionalContext {
    pub fn user(&self) -> Option<Arc<UserContext>> {
        match self {
            OptionalContext::User(user_context) => Some(user_context.clone()),
            OptionalContext::Guest(_) => None,
        }
    }

    pub fn session_id(&self) -> Uuid {
        match self {
            OptionalContext::User(user_context) => user_context.session_id,
            OptionalContext::Guest(guest_context) => guest_context.session_id,
        }
    }
}

impl Deref for User {
    type Target = UserContext;

    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

impl FromRequestParts<AppState> for User {
    type Rejection = (StatusCode, Json<ApiErrorResponse>);

    async fn from_request_parts(
        parts: &mut axum::http::request::Parts,
        state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        let user = auth_user(parts, state).await?.user();
        match user {
            Some(user) => Ok(Self(user)),
            None => Err((StatusCode::UNAUTHORIZED, UserNotAuthorized.into())),
        }
    }
}

impl FromRequestParts<AppState> for OptionalUser {
    type Rejection = (StatusCode, Json<ApiErrorResponse>);

    async fn from_request_parts(
        parts: &mut axum::http::request::Parts,
        state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        match auth_user(parts, state).await {
            Ok(ctx) => Ok(Self(ctx)),
            Err((StatusCode::INTERNAL_SERVER_ERROR, err)) => {
                Err((StatusCode::INTERNAL_SERVER_ERROR, err))
            }
            Err(_) => Ok(Self(OptionalContext::Guest(GuestContext {
                session_id: Uuid::new_v4(),
            }))),
        }
    }
}

async fn auth_user(
    parts: &mut axum::http::request::Parts,
    state: &AppState,
) -> Result<OptionalContext, (StatusCode, Json<ApiErrorResponse>)> {
    if let Some(user) = parts.extensions.get::<User>() {
        return Ok(OptionalContext::User(user.0.clone()));
    }

    if let Some(opt_user) = parts.extensions.get::<OptionalUser>() {
        return Ok(opt_user.0.clone());
    }

    let jar = parts
        .extract::<CookieJar>()
        .await
        .map_err(|_| (StatusCode::UNAUTHORIZED, SessionTokenMissing.into()))?;

    let token = jar
        .get(SESSION_COOKIE_NAME)
        .map(|c| c.value().to_string())
        .ok_or((StatusCode::UNAUTHORIZED, SessionTokenMissing.into()))?;

    let uuid = Uuid::parse_str(&token)
        .map_err(|_| (StatusCode::UNAUTHORIZED, SessionTokenFormatInvalid.into()))?;

    let user = sqlx::query_as::<_, DbUser>(
        r#"
        UPDATE sessions s
        SET expires_at = NOW() + INTERVAL '7 days'
        FROM users u
        WHERE s.user_id = u.id
          AND s.token = $1
          AND s.expires_at > NOW()
        RETURNING u.*
        "#,
    )
    .bind(uuid)
    .fetch_optional(&state.db)
    .await
    .map_err(to_500)?;

    if let Some(user) = user {
        return Ok(OptionalContext::User(Arc::new(UserContext {
            user,
            session_id: uuid,
        })));
    }

    let deleted =
        sqlx::query_scalar::<_, Uuid>("DELETE FROM sessions WHERE token = $1 RETURNING token")
            .bind(uuid)
            .fetch_optional(&state.db)
            .await
            .map_err(to_500)?;

    if deleted.is_none() {
        return Ok(OptionalContext::Guest(GuestContext { session_id: uuid }));
    }

    Err((StatusCode::UNAUTHORIZED, SessionTokenExpired.into()))
}
