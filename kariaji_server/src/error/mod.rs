use std::panic::Location;

use axum::{Json, http::StatusCode};
use serde::Serialize;

pub mod auth;
pub mod user;

#[derive(Debug, Clone, Serialize, utoipa::ToSchema)]
pub struct ApiErrorResponse {
    pub code: &'static str,
    #[serde(skip_serializing_if = "serde_json::Value::is_null")]
    pub args: serde_json::Value,
}

pub type ApiRes<T> = Result<T, (StatusCode, Json<ApiErrorResponse>)>;

#[macro_export]
macro_rules! impl_api_error {
    ($($name:ident),+ $(,)?) => {
        $(
            impl From<$name> for axum::Json<$crate::error::ApiErrorResponse> {
                fn from(value: $name) -> Self {
                    axum::Json($crate::error::ApiErrorResponse {
                        code: stringify!($name),
                        args: serde_json::to_value(&value).unwrap_or(serde_json::Value::Null),
                    })
                }
            }
        )+
    };
}

#[track_caller]
pub fn to_500<E: std::fmt::Display>(e: E) -> (StatusCode, Json<ApiErrorResponse>) {
    let location = Location::caller();
    tracing::error!("at {}:{}: {}", location.file(), location.line(), e);
    (StatusCode::INTERNAL_SERVER_ERROR, ServerError.into())
}

#[derive(Default, Debug, Serialize)]
pub struct ServerError;

#[derive(Default, Debug, Serialize)]
pub struct ValidationFailed(pub serde_json::Value);

#[derive(Default, Debug, Serialize)]
pub struct CookieJarMissing;

impl_api_error!(ServerError, ValidationFailed, CookieJarMissing);
