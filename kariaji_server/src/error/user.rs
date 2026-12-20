use serde::Serialize;

use crate::impl_api_error;

#[derive(Default, Debug, Serialize)]
pub struct UserNotFound;

#[derive(Debug, Serialize)]
pub struct UserWithEmailAlreadyExists;

impl_api_error!(UserNotFound, UserWithEmailAlreadyExists);
