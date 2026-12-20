use std::fs;

use sqlx::{
    Executor,
    postgres::{PgConnectOptions, PgPoolOptions},
};

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    dotenvy::dotenv().ok();

    let database_url =
        std::env::var("DATABASE_URL").expect("DATABASE_URL environment variable must be set");

    let connect_opts = database_url.parse::<PgConnectOptions>()?;

    let pool = PgPoolOptions::new()
        .max_connections(5)
        .connect_with(connect_opts)
        .await?;

    sqlx::migrate!("./migrations").run(&pool).await?;

    let seed_query = fs::read_to_string("./seed.sql")
        .expect("Failed to read ./seed.sql. Make sure it exists in the project root.");

    println!("Running database seeder...");
    pool.execute(seed_query.as_str()).await?;
    println!("Database seeded successfully!");

    Ok(())
}
