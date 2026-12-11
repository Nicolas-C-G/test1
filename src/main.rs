mod khipu;
mod shop;

use std::{env, net::SocketAddr, process::ExitCode};

use sqlx::postgres::PgPoolOptions;

#[tokio::main]
async fn main() -> ExitCode {
    tracing_subscriber::fmt()
        .json()
        .with_writer(std::io::stdout)
        .init();
    let _ = dotenvy::dotenv();
    if env::args().nth(1).as_deref() == Some("probe") {
        let result = match env::var("KHIPU_API_KEY")
            .ok()
            .and_then(khipu::Client::production)
        {
            Some(client) => client.bank().await.map(|_| "demobank_available"),
            None => Err("missing_api_key"),
        };
        let outcome = match result {
            Ok(outcome) | Err(outcome) => outcome,
        };
        tracing::info!(operation = "credential_probe", outcome);
        return if result.is_ok() {
            ExitCode::SUCCESS
        } else {
            ExitCode::FAILURE
        };
    }
    match serve().await {
        Ok(()) => ExitCode::SUCCESS,
        Err(outcome) => {
            tracing::error!(operation = "startup", outcome);
            ExitCode::FAILURE
        }
    }
}

async fn serve() -> Result<(), &'static str> {
    let addr: SocketAddr = env::var("BIND_ADDR")
        .unwrap_or_else(|_| "127.0.0.1:3000".into())
        .parse()
        .map_err(|_| "invalid_bind_address")?;
    let provider = match env::var("PAYMENT_MODE").as_deref() {
        Ok("mock") | Err(_) => None,
        Ok("khipu") => Some(khipu::Config::from_env().ok_or("invalid_khipu_configuration")?),
        Ok(_) => return Err("invalid_payment_mode"),
    };
    let db = PgPoolOptions::new()
        .connect(&env::var("DATABASE_URL").map_err(|_| "missing_database_url")?)
        .await
        .map_err(|_| "database_connection_failed")?;
    sqlx::migrate!()
        .run(&db)
        .await
        .map_err(|_| "database_migration_failed")?;
    let listener = tokio::net::TcpListener::bind(addr)
        .await
        .map_err(|_| "bind_failed")?;
    tracing::info!(operation = "startup", outcome = "ready", address = %addr);
    axum::serve(listener, shop::router(shop::App { db, provider }))
        .await
        .map_err(|_| "serve_failed")
}
