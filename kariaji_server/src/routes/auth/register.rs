use argon2::{Argon2, PasswordHasher};
use axum::{Json, extract::State, http::StatusCode};
use axum_extra::extract::CookieJar;
use password_hash::{SaltString, rand_core::OsRng};
use serde::Deserialize;
use validator::Validate;

use crate::{
    AppState,
    db::DbUser,
    error::{ApiRes, ValidationFailed, to_500, user::UserWithEmailAlreadyExists},
    session::create_user_session,
};

#[derive(Debug, Deserialize, Validate)]
pub struct UserInfo {
    #[validate(length(min = 1))]
    pub given_name: String,
    #[validate(length(min = 1))]
    pub family_name: String,
    #[validate(email)]
    pub email: String,
    #[validate(length(min = 8))]
    pub password: String,
}

pub async fn register(
    State(state): State<AppState>,
    jar: CookieJar,
    Json(payload): Json<UserInfo>,
) -> ApiRes<(CookieJar, Json<DbUser>)> {
    if let Err(e) = payload.validate() {
        return Err((
            StatusCode::BAD_REQUEST,
            ValidationFailed(serde_json::to_value(e.errors()).unwrap_or_default()).into(),
        ));
    }

    let salt = SaltString::generate(&mut OsRng);
    let hashed_pw = Argon2::default()
        .hash_password(payload.password.as_bytes(), &salt)
        .map_err(to_500)?
        .to_string();

    let user = sqlx::query_as::<_, DbUser>(
        r#"
        INSERT INTO users (email, password_hash, given_name, family_name)
        VALUES ($1, $2, $3, $4)
        RETURNING *
        "#,
    )
    .bind(&payload.email)
    .bind(&hashed_pw)
    .bind(&payload.given_name)
    .bind(&payload.family_name)
    .fetch_one(&state.db)
    .await
    .map_err(|e| {
        if let Some(db_err) = e.as_database_error()
            && db_err.code().as_deref() == Some("23505")
        {
            return (StatusCode::BAD_REQUEST, UserWithEmailAlreadyExists.into());
        }
        to_500(e)
    })?;

    let jar = create_user_session(&state.db, jar, user.id, state.cookie_secure).await?;

    Ok((jar, Json(user)))
}
