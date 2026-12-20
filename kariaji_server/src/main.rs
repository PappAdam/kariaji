use std::sync::{Arc, atomic::AtomicBool};

use axum::Router;
use sqlx::{
    PgPool,
    postgres::{PgConnectOptions, PgPoolOptions},
};
use tower_http::trace::TraceLayer;
use tracing_subscriber::EnvFilter;
use utoipa::OpenApi;
use utoipa_swagger_ui::SwaggerUi;

use crate::{
    cors::cors_layer,
    routes::{admins, auth, me, recovery, routers},
};

pub mod cors;
pub mod db;
pub mod error;
pub mod extractors;
pub mod routes;
pub mod session;

#[derive(OpenApi)]
#[openapi(paths(
    routes::health_check,
    me::get_me,
    admins::get_admins,
    auth::register::register,
    auth::login::create_session,
    auth::logout::close_session,
    recovery::submit_recovery,
))]
pub struct ApiDoc;

#[derive(Clone)]
pub struct AppState {
    pub db: PgPool,
    pub cookie_secure: bool,
    pub state: Arc<AtomicBool>,
}

fn parse_cookie_secure() -> bool {
    match std::env::var("COOKIE_SECURE") {
        Ok(val) => matches!(
            val.trim().to_ascii_lowercase().as_str(),
            "1" | "true" | "yes"
        ),
        Err(_) => !cfg!(debug_assertions),
    }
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

    sqlx::migrate!("./migrations").run(&pool).await?;

    let app_state = AppState {
        db: pool,
        cookie_secure: parse_cookie_secure(),
        state: Arc::new(AtomicBool::new(false)),
    };

    let app = Router::new()
        .merge(routers())
        .merge(SwaggerUi::new("/swagger-ui").url("/api-docs/openapi.json", ApiDoc::openapi()))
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
