use anyhow::Result;

use axum::{
    extract::{
        Query, State,
        connect_info::ConnectInfo,
        ws::{CloseFrame, Message, WebSocket, WebSocketUpgrade},
    },
    http::StatusCode,
    response::{IntoResponse, Response},
};
use axum_extra::TypedHeader;
use chrono::{DateTime, Utc};
use serde::Deserialize;
use tokio::time::timeout;

use std::ops::ControlFlow;
use std::{
    net::SocketAddr,
    time::{Duration, Instant},
};

use shared::{
    constants::{DATA_VERSION, DATA_VERSION_MISMATCH_CLOSE_CODE},
    data::realms::Realm,
    messages::{
        client::{ClientConnectMessage, ClientMessage},
        server::{ConnectMessage, ErrorMessage, ErrorType, ServerDownMessage, ServerMessage},
    },
};

use crate::{
    app_state::AppState,
    auth,
    db::{self},
    game::{
        GameInstance,
        sessions::{Session, SessionsStore},
        systems::sessions_controller,
    },
    rest::{
        AppError,
        utils::{verify_character_not_deleted, verify_character_user},
    },
    websocket::WebSocketConnection,
};

const CLIENT_INACTIVITY_TIMEOUT: Duration = Duration::from_secs(60);

#[derive(Deserialize)]
pub struct GameHandshake {
    data_version: Option<String>,
}

pub async fn handler(
    ws: WebSocketUpgrade,
    Query(handshake): Query<GameHandshake>,
    user_agent: Option<TypedHeader<headers::UserAgent>>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    State(app_state): State<AppState>,
) -> Response {
    if app_state.shutdown.is_cancelled() {
        return StatusCode::SERVICE_UNAVAILABLE.into_response();
    }

    let user_agent = if let Some(TypedHeader(user_agent)) = user_agent {
        user_agent.to_string()
    } else {
        String::from("Unknown browser")
    };
    tracing::info!("`{user_agent}` at {addr} connected.");

    let task = app_state.game_tasks.token();
    ws.max_frame_size(8192)
        .max_message_size(8192)
        .on_upgrade(move |socket| async move {
            let _task = task;
            handle_socket(socket, addr, app_state, handshake).await;
        })
}

async fn handle_socket(
    mut socket: WebSocket,
    addr: SocketAddr,
    app_state: AppState,
    handshake: GameHandshake,
) {
    if handshake
        .data_version
        .as_deref()
        .is_some_and(|version| version != DATA_VERSION)
    {
        let close = Message::Close(Some(CloseFrame {
            code: DATA_VERSION_MISMATCH_CLOSE_CODE,
            reason: DATA_VERSION.into(),
        }));
        let result = timeout(Duration::from_secs(2), async {
            socket.send(close).await?;
            while let Some(message) = socket.recv().await {
                if matches!(message?, Message::Close(_)) {
                    break;
                }
            }
            Ok::<_, axum::Error>(())
        })
        .await;
        if !matches!(&result, Ok(Ok(()))) {
            tracing::debug!(%addr, ?result, "data version mismatch close did not complete");
        }
        return;
    }

    let mut conn = WebSocketConnection::establish(
        socket,
        addr,
        CLIENT_INACTIVITY_TIMEOUT,
        app_state.shutdown.clone(),
    );
    let mut pending_connect = None;

    if let Some(start_at) = app_state.app_settings.game_start_at_utc
        && start_at > Utc::now()
    {
        tracing::info!(%addr, %start_at, "waiting for game server start time");
        if let Err(e) = conn
            .send(
                &ServerDownMessage {
                    expected_launch_time: start_at,
                }
                .into(),
            )
            .await
        {
            tracing::error!(%addr, "failed to send server-down message: {e}");
            return;
        }

        pending_connect = match wait_for_game_start(&mut conn, start_at).await {
            Ok(connect) => connect,
            Err(e) => {
                tracing::info!(%addr, "connection ended while waiting for game server: {e}");
                return;
            }
        };

        if pending_connect.as_ref().is_none_or(|connect| {
            auth::authorize_access_jwt(&app_state.app_settings, &connect.jwt).is_none()
        }) {
            pending_connect = None;
            if let Err(e) = conn.send(&ConnectMessage {}.into()).await {
                tracing::error!(%addr, "failed to request refreshed connection: {e}");
                return;
            }
        }
    }

    tracing::debug!("waiting for client to connect...");
    let mut session = match timeout(Duration::from_secs(30), async {
        match pending_connect {
            Some(connect) => handle_connect(&app_state, connect).await,
            None => wait_for_connect(&app_state, &mut conn).await,
        }
    })
    .await
    {
        Err(e) => {
            tracing::error!("connection timeout: {}", e);
            return;
        }
        Ok(Err(e)) => {
            tracing::error!("unable to connect: {}", e);
            if !conn.is_disconnected() {
                conn.send(
                    &ErrorMessage {
                        error_type: ErrorType::Server,
                        message: e.to_string(),
                        must_disconnect: true,
                    }
                    .into(),
                )
                .await
                .unwrap_or_else(|e| tracing::error!("failed to send error message: {}", e));
            }
            return;
        }
        Ok(Ok(session)) => session,
    };
    tracing::debug!("client connected");

    let game = GameInstance::new(
        &mut conn,
        session.user_id,
        &session.character_id,
        &mut session.game_data,
        app_state.db_pool.clone(),
        app_state.chat_integration.clone(),
        app_state.master_store,
        app_state.sessions_store.clone(),
    );

    let character_id = session.character_id;

    let result = game.run(&app_state.shutdown).await;
    let shutting_down = app_state.shutdown.is_cancelled();
    match result {
        Ok(()) if !shutting_down => {
            if let Err(e) = handle_disconnect(&app_state.sessions_store, session).await {
                tracing::error!("error handling disconnect for '{addr}': {e}")
            }
        }
        Ok(()) => {}
        Err(e) => tracing::error!("error running game: {e}"),
    }

    db::game_sessions::end_session(&app_state.db_pool, &character_id)
        .await
        .unwrap_or_else(|e| tracing::error!("error ending session for '{character_id}': {e}"));

    if !shutting_down {
        conn.send(&ServerMessage::Disconnect)
            .await
            .unwrap_or_else(|_| tracing::warn!("failed to send disconnection message"));
    }

    // returning from the handler closes the websocket connection
    tracing::info!("websocket context '{addr}' destroyed");
}

async fn wait_for_game_start(
    conn: &mut WebSocketConnection,
    start_at: DateTime<Utc>,
) -> Result<Option<ClientConnectMessage>> {
    let mut pending_connect = None;

    loop {
        let Ok(wait_duration) = (start_at - Utc::now()).to_std() else {
            return Ok(pending_connect);
        };

        tokio::select! {
            _ = tokio::time::sleep(wait_duration) => {
                if conn.is_disconnected() {
                    return Err(anyhow::format_err!("disconnected"));
                }
                return Ok(pending_connect);
            }
            message = conn.block_receive() => {
                match message {
                    ControlFlow::Continue(ClientMessage::Connect(connect)) => {
                        pending_connect = Some(*connect);
                    }
                    ControlFlow::Break(_) => {
                        return Err(anyhow::format_err!("disconnected"));
                    }
                    _ => {}
                }
            }
        }
    }
}

async fn wait_for_connect(app_state: &AppState, conn: &mut WebSocketConnection) -> Result<Session> {
    loop {
        match conn.block_receive().await {
            ControlFlow::Continue(ClientMessage::Connect(msg)) => {
                return handle_connect(app_state, *msg).await;
            }
            ControlFlow::Break(_) => {
                return Err(anyhow::format_err!("disconnected"));
            }
            _ => {}
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
}

async fn handle_connect(
    app_state: &AppState,
    // conn: &mut WebSocketConnection,
    msg: ClientConnectMessage,
) -> Result<Session> {
    tracing::info!("connect: {}", msg.character_id);

    let user = auth::authorize_access_jwt(&app_state.app_settings, &msg.jwt)
        .ok_or(AppError::Unauthorized("invalid token".to_string()))?;

    let user_character = db::characters::read_character(&app_state.db_pool, &msg.character_id)
        .await?
        .ok_or(AppError::NotFound)?;

    verify_character_user(&user_character, &user)?;
    verify_character_not_deleted(&user_character)?;

    let realm: Realm = (&user_character.realm_id).into();
    if !realm.allow_parallel_characters()
        && db::game_instances::is_user_instance_running(
            &app_state.db_pool,
            &user_character.user_id,
            &user_character.realm_id,
            &user_character.character_id,
        )
        .await?
    {
        return Err(AppError::UserError(
            "Another character is already Grinding in this Realm".into(),
        )
        .into());
    }

    // conn.send(&ConnectMessage {}.into()).await?;

    // Must be the last thing we do because we cannot fail after
    let session = sessions_controller::create_session(
        &app_state.db_pool,
        &app_state.sessions_store,
        &app_state.master_store,
        user_character,
        realm.allow_parallel_characters(),
        msg.area_config,
    )
    .await?;

    Ok(session)
}

async fn handle_disconnect(sessions_store: &SessionsStore, mut session: Session) -> Result<()> {
    session.last_active = Instant::now();

    if !session.game_data.terminate_grind && !session.game_data.pause_grind {
        sessions_store
            .sessions
            .insert(session.character_id, session);
    }

    Ok(())
}
