use std::{net::SocketAddr, sync::Arc};

use axum::{
    Router,
    routing::{any, get},
};
use http::{
    HeaderName, HeaderValue, Method,
    header::{AUTHORIZATION, CONTENT_TYPE},
};
use tokio::signal;
use tokio_util::{sync::CancellationToken, task::TaskTracker};
use tower_http::{
    cors::CorsLayer,
    set_header::SetResponseHeaderLayer,
    trace::{DefaultMakeSpan, TraceLayer},
};
use tracing_subscriber::{layer::SubscriberExt, util::SubscriberInitExt};

use backend_shared::{profanities_checker::ProfanitiesChecker, signature};
use shared::constants::{DATA_VERSION, DATA_VERSION_HEADER};

use backend::{
    app_state::{AppSettings, AppState},
    db::{self, pool},
    email::EmailService,
    game::{
        data::master_store::MasterStore, sessions::SessionsStore, systems::sessions_controller,
    },
    integration::{chat::ChatIntegration, discord::DiscordIntegration},
    rest, tasks, websocket,
};

#[tokio::main]
async fn main() {
    let _ = dotenvy::dotenv();

    let master_store = MasterStore::load_from_folder("data", signature::load_hmac_key("HMAC_KEY"))
        .await
        .expect("couldn't load master game data");

    // TODO: depending on environment, only install necessary
    sqlx::any::install_default_drivers();

    let db_pool =
        pool::create_pool(&std::env::var("DATABASE_URL").expect("missing 'DATABASE_URL' setting"))
            .await
            .expect("failed to connect to database");

    pool::migrate(&db_pool)
        .await
        .expect("failed to migrate database");

    migrate_data(&db_pool, &master_store)
        .await
        .expect("failed to migrate data");

    check_peek_data_compatibility(&db_pool, &master_store)
        .await
        .expect("incompatible data in running instances");

    db::game_sessions::clean_all_sessions(&db_pool)
        .await
        .expect("couldn't clean game sessions");

    let default_level = if cfg!(debug_assertions) {
        format!("{}=debug,tower_http=debug", env!("CARGO_CRATE_NAME"))
    } else {
        format!("{}=info,tower_http=info", env!("CARGO_CRATE_NAME"))
    };

    tracing_subscriber::registry()
        .with(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| default_level.into()),
        )
        .with(tracing_subscriber::fmt::layer())
        .init();

    let tracer_layer =
        TraceLayer::new_for_http().make_span_with(DefaultMakeSpan::default().include_headers(true));

    let cors_origins = std::env::var("CORS_ORIGINS")
        .expect("missing 'CORS_ORIGINS'")
        .split(',')
        .map(|s| s.trim().parse::<HeaderValue>().unwrap())
        .collect::<Vec<_>>();

    let cors_layer = CorsLayer::new()
        .allow_origin(cors_origins)
        .allow_methods([Method::GET, Method::POST, Method::DELETE])
        .allow_headers([CONTENT_TYPE, AUTHORIZATION])
        .expose_headers([HeaderName::from_static(DATA_VERSION_HEADER)])
        .allow_credentials(true);

    let sessions_store = SessionsStore::new();
    let shutdown = CancellationToken::new();
    let game_tasks = TaskTracker::new();

    let purge_sessions_handle = tokio::spawn(tasks::purge_sessions(
        db_pool.clone(),
        sessions_store.clone(),
        shutdown.clone(),
    ));

    let app_state = AppState {
        app_settings: AppSettings::from_env(),
        db_pool: db_pool.clone(),
        email_service: EmailService::from_env(),
        master_store,
        sessions_store: sessions_store.clone(),
        game_tasks: game_tasks.clone(),
        discord_integration: DiscordIntegration::from_env(),
        chat_integration: ChatIntegration::from_env(),
        profanities_checker: Arc::new(
            ProfanitiesChecker::load_from_file(
                "profanities/strong_profanities.txt",
                "profanities/weak_profanities.txt",
            )
            .expect("failed to load profanities"),
        ),
        shutdown: shutdown.clone(),
    };

    let app = Router::new()
        .route("/", get(|| async { "OK" }))
        .merge(rest::routes(app_state.clone()))
        .route("/ws", any(websocket::handler))
        .with_state(app_state.clone())
        .layer(tracer_layer)
        .layer(cors_layer)
        .layer(SetResponseHeaderLayer::overriding(
            HeaderName::from_static(DATA_VERSION_HEADER),
            HeaderValue::from_static(DATA_VERSION),
        ));

    let listener = tokio::net::TcpListener::bind("0.0.0.0:4200").await.unwrap();
    tracing::debug!("listening on {}", listener.local_addr().unwrap());
    let shutdown_signal = shutdown.clone();
    let server_result = axum::serve(
        listener,
        app.into_make_service_with_connect_info::<SocketAddr>(),
    )
    .with_graceful_shutdown(async move {
        wait_for_shutdown_signal().await;
        tracing::info!("shutdown requested, draining game sessions");
        shutdown_signal.cancel();
    })
    .await;
    shutdown.cancel();
    if let Err(e) = server_result {
        tracing::error!("HTTP server failed: {e}");
    }

    // HTTP handlers have drained, so all WebSocket upgrades are already tracked.
    game_tasks.close();
    game_tasks.wait().await;
    if let Err(e) = purge_sessions_handle.await {
        tracing::error!("session purge task failed: {e}");
    }

    if let Err(e) = sessions_controller::save_all_sessions(&db_pool, &sessions_store).await {
        tracing::error!("failed to save all sessions: {}", e);
    }

    tracing::info!("server shutdown complete");
}

async fn wait_for_shutdown_signal() {
    #[cfg(unix)]
    let terminate = async {
        signal::unix::signal(signal::unix::SignalKind::terminate())
            .expect("failed to register SIGTERM handler")
            .recv()
            .await;
    };
    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();

    tokio::select! {
        result = signal::ctrl_c() => {
            if let Err(e) = result {
                tracing::error!("failed to listen for Ctrl+C: {e}");
            }
        }
        _ = terminate => {}
    }
}

async fn migrate_data(db_pool: &db::DbPool, master_store: &MasterStore) -> anyhow::Result<()> {
    let _ = master_store;
    // db::migrations::migration_0_2_01_to_0_3_00::migrate(db_pool).await?;
    // db::migrations::migration_0_3_00_to_0_4_00::migrate(db_pool, master_store).await?;
    // db::migrations::migration_0_4_00_to_0_4_01::migrate(db_pool).await?;
    // db::migrations::migration_0_4_02_to_0_4_03::migrate(db_pool).await?;
    // db::migrations::migration_0_4_03_to_0_4_04::migrate(db_pool).await?;
    db::migrations::migration_0_4_04_to_0_4_05::migrate(db_pool).await?;
    Ok(())
}

async fn check_peek_data_compatibility(
    db_pool: &db::DbPool,
    master_store: &MasterStore,
) -> anyhow::Result<()> {
    db::game_instances::peek_game_instances(db_pool, master_store).await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn test_master_store() {
        MasterStore::load_from_folder("../data", Default::default())
            .await
            .unwrap();
    }
}
