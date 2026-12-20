use argon2::{Argon2, PasswordHash, PasswordVerifier};
use axum::{Json, extract::State, http::StatusCode};
use axum_extra::extract::CookieJar;
use serde::Deserialize;
use utoipa::ToSchema;

use crate::{
    AppState,
    db::DbUser,
    error::{
        ApiRes,
        auth::{EmailOrPasswordInvalid, PasswordAuthNotSet},
        to_500,
    },
    session::create_user_session,
};

#[derive(Debug, Deserialize, ToSchema)]
pub struct LoginUser {
    #[schema(example = "john.doe@example.com")]
    pub email: String,
    #[schema(example = "super_secret_password")]
    pub password: String,
}

#[utoipa::path(
    post,
    path = "/auth/login",
    tag = "Authentication",
    request_body = LoginUser,
    responses(
        (status = 200, description = "Login successful", headers(
            ("Set-Cookie" = String, description = "The session_id cookie containing the UUID token")
        )),
        (status = 400, description = "Bad Request (e.g., Missing password hash in DB)"),
        (status = 401, description = "Invalid email or password"),
        (status = 500, description = "Internal Server Error")
    )
)]
pub async fn create_session(
    State(state): State<AppState>,
    jar: CookieJar,
    Json(payload): Json<LoginUser>,
) -> ApiRes<(CookieJar, StatusCode)> {
    let user = sqlx::query_as::<_, DbUser>("SELECT * FROM users WHERE email = $1")
        .bind(&payload.email)
        .fetch_optional(&state.db)
        .await
        .map_err(to_500)?
        .ok_or((StatusCode::UNAUTHORIZED, EmailOrPasswordInvalid.into()))?;

    let user_pw_hash = user
        .password_hash
        .ok_or((StatusCode::BAD_REQUEST, PasswordAuthNotSet.into()))?;

    let parsed_hash = PasswordHash::new(&user_pw_hash).map_err(to_500)?;

    if Argon2::default()
        .verify_password(payload.password.as_bytes(), &parsed_hash)
        .is_err()
    {
        return Err((StatusCode::UNAUTHORIZED, EmailOrPasswordInvalid.into()));
    }

    let jar = create_user_session(&state.db, jar, user.id, state.cookie_secure).await?;

    Ok((jar, StatusCode::OK))
}

#[cfg(test)]
mod tests {
    use argon2::{Argon2, Params, PasswordHash, PasswordHasher, PasswordVerifier};
    use password_hash::{SaltString, rand_core::OsRng};

    #[test]
    fn default_argon2_verifies_minimal_cost_hash() {
        let params = Params::new(8, 1, 1, None).unwrap();
        let hasher = Argon2::new(argon2::Algorithm::Argon2id, argon2::Version::V0x13, params);
        let salt = SaltString::generate(&mut OsRng);
        let phc = hasher
            .hash_password(b"suRESUrEjOLEsZ0123", &salt)
            .unwrap()
            .to_string();

        let parsed = PasswordHash::new(&phc).unwrap();
        assert!(
            Argon2::default()
                .verify_password(b"suRESUrEjOLEsZ0123", &parsed)
                .is_ok()
        );
    }
}
