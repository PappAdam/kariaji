use std::sync::{Arc, atomic::AtomicBool};

use axum::Router;
use sqlx::{
    PgPool,
    postgres::{PgConnectOptions, PgPoolOptions},
};
use tokio::sync::broadcast;
use tower_http::trace::TraceLayer;
use tracing_subscriber::EnvFilter;

use crate::{cors::cors_layer, routes::routers};

pub mod cors;
pub mod db;
pub mod error;
pub mod extractors;
pub mod routes;
pub mod session;

#[derive(Clone)]
pub struct AppState {
    pub db: PgPool,
    pub cookie_secure: bool,
    pub state: Arc<AtomicBool>,
    pub open_tx: broadcast::Sender<()>,
    pub box_open_hash: String,
}

/// Parses a boolean environment variable, falling back to `default` if unset.
fn parse_bool_env(name: &str, default: bool) -> bool {
    match std::env::var(name) {
        Ok(val) => matches!(
            val.trim().to_ascii_lowercase().as_str(),
            "1" | "true" | "yes"
        ),
        Err(_) => default,
    }
}

/// Drops and recreates the `public` schema so migrations start from a clean state.
async fn reset_public_schema(pool: &PgPool) -> Result<(), sqlx::Error> {
    tracing::warn!("RESET_DB_ON_START enabled; resetting public schema");
    sqlx::query("DROP SCHEMA IF EXISTS public CASCADE")
        .execute(pool)
        .await?;
    sqlx::query("CREATE SCHEMA public").execute(pool).await?;
    Ok(())
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info")),
        )
        .init();

    dotenvy::dotenv().ok();

    let database_url =
        std::env::var("DATABASE_URL").expect("DATABASE_URL environment variable must be set");
    let bind_addr = std::env::var("BIND_ADDR").unwrap_or_else(|_| "0.0.0.0:3000".to_string());

    let connect_opts = database_url.parse::<PgConnectOptions>()?;
    let pool = PgPoolOptions::new()
        .max_connections(10)
        .connect_with(connect_opts)
        .await?;

    if parse_bool_env("RESET_DB_ON_START", false) {
        reset_public_schema(&pool).await?;
    }

    sqlx::migrate!("./migrations").run(&pool).await?;

    let (open_tx, _) = broadcast::channel(16);
    let box_open_hash = std::env::var("BOX_OPEN_HASH")
        .unwrap_or_default()
        .trim()
        .to_string();
    if box_open_hash.is_empty() {
        tracing::warn!("BOX_OPEN_HASH is not set; WebSocket open commands will not be sent");
    }

    let app_state = AppState {
        db: pool,
        cookie_secure: parse_bool_env("COOKIE_SECURE", !cfg!(debug_assertions)),
        state: Arc::new(AtomicBool::new(false)),
        open_tx,
        box_open_hash,
    };

    let app = Router::new()
        .merge(routers())
        .layer(TraceLayer::new_for_http())
        .layer(cors_layer())
        .with_state(app_state);

    let listener = tokio::net::TcpListener::bind(&bind_addr).await?;
    tracing::info!("Listening on {}", bind_addr);

    axum::serve(listener, app).await?;

    Ok(())
}

#[cfg(test)]
mod tests {
    use axum::Json;
    use axum_extra::extract::CookieJar;
    use uuid::Uuid;

    use crate::{
        error::{ApiErrorResponse, auth::EmailOrPasswordInvalid},
        session::{SESSION_COOKIE_NAME, build_guest_cookie, clear_session_cookie},
    };

    #[test]
    fn api_error_serializes_code() {
        let Json(resp): Json<ApiErrorResponse> = EmailOrPasswordInvalid.into();
        let val = serde_json::to_value(resp).unwrap();
        assert_eq!(val["code"], "EmailOrPasswordInvalid");
        assert!(val.get("args").is_none());
    }

    #[test]
    fn guest_cookie_and_clear_cookie_work() {
        let id = Uuid::new_v4();
        let cookie = build_guest_cookie(id, false);
        assert_eq!(cookie.name(), SESSION_COOKIE_NAME);
        assert_eq!(cookie.value(), id.to_string());
        assert_eq!(cookie.http_only(), Some(true));
        assert_eq!(cookie.secure(), Some(false));

        let jar = CookieJar::new().add(cookie);
        assert!(jar.get(SESSION_COOKIE_NAME).is_some());

        let cleared = clear_session_cookie(jar, false);
        assert!(cleared.get(SESSION_COOKIE_NAME).is_none());
    }
}
