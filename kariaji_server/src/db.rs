use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::FromRow;
use uuid::Uuid;

#[derive(Debug, Serialize, Deserialize, FromRow, utoipa::ToSchema, Clone)]
pub struct DbUser {
    pub id: i64,
    pub given_name: String,
    pub family_name: String,
    pub email: String,
    pub role: String,
    #[serde(skip)]
    pub password_hash: Option<String>,
    pub created_at: DateTime<Utc>,
    pub pfp_url: String,
}

#[derive(Debug, Serialize, Deserialize, FromRow, utoipa::ToSchema, Clone)]
pub struct DbSessionToken {
    #[schema(value_type = String)]
    pub token: Uuid,
    pub user_id: i64,
    pub expires_at: DateTime<Utc>,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Serialize, Deserialize, FromRow, utoipa::ToSchema, Clone)]
pub struct DbMessage {
    pub id: i64,
    pub sender_id: i64,
    pub recipient_id: Option<i64>,
    pub content: String,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Serialize, Deserialize, FromRow, utoipa::ToSchema, Clone)]
pub struct DbLog {
    pub id: i64,
    pub user_id: i64,
    pub action: String,
    pub details: String,
    pub created_at: DateTime<Utc>,
}
