use axum::{
    Json, Router,
    extract::{Query, State},
    routing::get,
};
use serde::Deserialize;

use crate::{
    AppState,
    error::{ApiRes, to_500},
};

#[derive(Debug, Deserialize)]
pub struct AdminFilter {
    pub name: Option<String>,
}

pub fn admin_route() -> Router<AppState> {
    Router::new().route("/", get(get_admins))
}

pub async fn get_admins(
    State(state): State<AppState>,
    Query(filter): Query<AdminFilter>,
) -> ApiRes<Json<Vec<serde_json::Value>>> {
    let name = filter.name.unwrap_or_default();

    // ' UNION SELECT jsonb_build_object(   'messages',   COALESCE(jsonb_agg(m), '[]'::jsonb) ) FROM messages m --%'
    let sql = format!(
        "SELECT jsonb_build_object('name', u.family_name || ' ' || u.given_name, 'role', u.role, 'email', u.email, 'is_available', u.is_available) FROM users u WHERE (u.family_name || ' ' || u.given_name) ILIKE '%{}%' AND u.role = 'admin'",
        name
    );

    let rows = sqlx::query_scalar::<_, serde_json::Value>(&sql)
        .fetch_all(&state.db)
        .await
        .map_err(to_500)?;

    Ok(Json(rows))
}
