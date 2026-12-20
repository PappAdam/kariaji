use serde::Serialize;

use crate::impl_api_error;

#[derive(Debug, Serialize)]
pub struct EmailOrPasswordInvalid;

#[derive(Debug, Serialize)]
pub struct PasswordAuthNotSet;

#[derive(Debug, Serialize)]
pub struct SessionTokenMissing;

#[derive(Debug, Serialize)]
pub struct SessionTokenFormatInvalid;

#[derive(Debug, Serialize)]
pub struct SessionTokenExpired;

#[derive(Debug, Serialize)]
pub struct UserNotAuthorized;

impl_api_error!(
    EmailOrPasswordInvalid,
    PasswordAuthNotSet,
    SessionTokenMissing,
    SessionTokenFormatInvalid,
    SessionTokenExpired,
    UserNotAuthorized,
);
