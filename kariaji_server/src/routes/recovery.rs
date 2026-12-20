use std::sync::atomic::Ordering;

use axum::{Json, Router, extract::State, http::StatusCode, routing::post};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

use crate::{
    AppState,
    error::{ApiRes, ValidationFailed},
    extractors::auth_user::User,
    impl_api_error,
};

#[derive(Debug, Deserialize, ToSchema)]
pub struct RecoveryRequest {
    #[schema(example = "KARIAJI-1234")]
    pub code: String,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct RecoveryResponse {
    pub kind: &'static str,
}

#[derive(Debug, Serialize)]
pub struct InvalidRecoveryCode;

#[derive(Debug, Serialize)]
pub struct NaIlyenkorNagyBajVanInkabbSzoljXD;

impl_api_error!(InvalidRecoveryCode, NaIlyenkorNagyBajVanInkabbSzoljXD);

pub fn recovery_route() -> Router<AppState> {
    Router::new().route("/", post(submit_recovery))
}

#[utoipa::path(
    post,
    path = "/recovery",
    tag = "Recovery",
    request_body = RecoveryRequest,
    responses(
        (status = 200, description = "Recovery code processed", body = RecoveryResponse),
        (status = 400, description = "Invalid or empty recovery code"),
        (status = 401, description = "Unauthorized (Invalid or missing session cookie)")
    ),
    security(
        ("cookie_auth" = [])
    )
)]
pub async fn submit_recovery(
    State(mut state): State<AppState>,
    User(ctx): User,
    Json(payload): Json<RecoveryRequest>,
) -> ApiRes<(StatusCode, Json<RecoveryResponse>)> {
    let trimmed = payload.code.trim();
    if trimmed.is_empty() {
        return Err((
            StatusCode::BAD_REQUEST,
            ValidationFailed(serde_json::json!({ "code": ["must not be empty"] })).into(),
        ));
    }

    if let Ok(expected) = std::env::var("ENCRYPTION_KEY_CODE") {
        let expected_trimmed = expected.trim();
        if !expected_trimmed.is_empty() && trimmed == expected_trimmed {
            return Ok((
                StatusCode::OK,
                Json(RecoveryResponse { kind: "encryption" }),
            ));
        }
    } else {
        return Err((
            StatusCode::BAD_REQUEST,
            NaIlyenkorNagyBajVanInkabbSzoljXD.into(),
        ));
    }

    if let Ok(expected) = std::env::var("RECOVERY_CODE") {
        let expected_trimmed = expected.trim();
        if !expected_trimmed.is_empty() && trimmed != expected_trimmed {
            tracing::warn!(
                user_id = ctx.user.id,
                email = %ctx.user.email,
                "Invalid recovery code attempt"
            );
            return Err((StatusCode::BAD_REQUEST, InvalidRecoveryCode.into()));
        }

        tracing::info!(
            user_id = ctx.user.id,
            email = %ctx.user.email,
            "Recovery code submitted"
        );

        state.state.store(true, Ordering::Relaxed);

        Ok((StatusCode::OK, Json(RecoveryResponse { kind: "recovery" })))
    } else {
        return Err((
            StatusCode::BAD_REQUEST,
            NaIlyenkorNagyBajVanInkabbSzoljXD.into(),
        ));
    }
}
