use codee::{Encoder, binary::MsgpackSerdeCodec, string::JsonSerdeCodec};
use std::{
    collections::{HashMap, HashSet},
    ops::ControlFlow,
    sync::Arc,
};
use web_sys::CloseEvent;

use leptos::{prelude::*, task::spawn_local};
use leptos_use_storage::{use_local_storage, use_session_storage};
use leptos_use_websocket::{
    ConnectionReadyState, ReconnectLimit, UseWebSocketError, UseWebSocketOptions,
    UseWebSocketReturn, use_websocket_with_options,
};

use shared::data::item::ItemSpecs;
use shared_chat::{
    messages::{
        client::{ClientChatMessage, ClientConnectMessage, ClientPostMessage},
        server::{ErrorType, ServerChatMessage},
    },
    types::{CharacterId, ChatChannel, ChatContent, ChatMessage, LinkedItemBytes, UserId},
};

use crate::components::{
    accessibility::AccessibilityContext, backend_client::BackendClient, ui::toast::*,
};

const HEARTBEAT_PERIOD: u64 = 10_000;
const CHAT_HISTORY_CAPACITY: usize = 100;
const CHAT_HISTORY_STORAGE_KEY: &str = "chat_history";

#[derive(Clone)]
pub struct ChatContext {
    pub user_id: RwSignal<Option<UserId>>,

    pub users_map: RwSignal<HashMap<UserId, String>>,
    // TODO: Split in multiple buckets to keep longer system message than global
    pub messages: RwSignal<Vec<ChatMessage>>,
    set_stored_messages: WriteSignal<Vec<ChatMessage>>,
    pub send: Callback<(String, Option<CharacterId>)>,

    pub pinned: Signal<bool>,
    pub set_pinned: WriteSignal<Option<bool>>,
    pub minimized: RwSignal<bool>,
    pub opened: RwSignal<bool>,
    pub(super) has_unread: RwSignal<bool>,
    pub selected_channels: RwSignal<HashSet<ChatChannel>>,
    pub write_channel: RwSignal<ChatChannel>,
    pub linked_item: RwSignal<Option<Arc<ItemSpecs>>>,
}

impl ChatContext {
    pub fn link_item(&self, item_specs: Arc<ItemSpecs>) {
        self.linked_item.set(Some(item_specs.clone()));
        self.opened.set(true);
        self.minimized.set(false);
    }
}

#[component]
pub fn ChatProvider(url: String, children: Children) -> impl IntoView {
    let accessibility_context: AccessibilityContext = expect_context();
    let opened = RwSignal::new(!accessibility_context.is_on_mobile());
    let has_unread = RwSignal::new(false);
    Effect::new(move || {
        if opened.get() {
            has_unread.set(false);
        }
    });
    let (stored_pinned, set_pinned, _) =
        use_local_storage::<Option<bool>, JsonSerdeCodec>("chat_pinned");

    // Websocket
    let on_error_callback = {
        // let toaster = expect_context::<Toasts>();
        move |_e: UseWebSocketError<_, _>| {
            // show_toast(
            //     toaster,
            //     format!("Chat connection error: {e:?}"),
            //     ToastVariant::Error,
            // )
        }
    };

    let on_close_callback = {
        let toaster = expect_context::<Toasts>();
        move |e: CloseEvent| {
            // TODO: if debug
            if !e.was_clean() {
                show_toast(
                    toaster,
                    "Chat disconnected, trying to reconnect...",
                    ToastVariant::Info,
                )
            }
        }
    };

    let UseWebSocketReturn {
        ready_state,
        message,
        send,
        open,
        close,
        ..
    } = use_websocket_with_options::<ClientChatMessage, ServerChatMessage, MsgpackSerdeCodec, _, _>(
        &url,
        UseWebSocketOptions::default()
            .immediate(false)
            .reconnect_limit(ReconnectLimit::Infinite)
            .on_error(on_error_callback)
            .on_close(on_close_callback)
            .heartbeat::<ClientChatMessage, MsgpackSerdeCodec>(HEARTBEAT_PERIOD),
    );

    let backend = expect_context::<BackendClient>();
    Effect::new({
        let close = close.clone();
        move || {
            let is_auth = backend.track_authenticated();
            let state = ready_state.get_untracked();

            if is_auth
                && state != ConnectionReadyState::Open
                && state != ConnectionReadyState::Connecting
            {
                open();
            }

            if !is_auth {
                has_unread.set(false);
                if state == ConnectionReadyState::Open {
                    close();
                }
            }
        }
    });

    Effect::new({
        let send = send.clone();
        move || {
            let state = ready_state.get();
            if backend.is_authenticated() && state == ConnectionReadyState::Open {
                let send = send.clone();
                spawn_local(async move {
                    if let Ok(jwt) = backend.get_access_token().await {
                        send(&ClientConnectMessage { jwt }.into())
                    }
                });
            }
        }
    });

    // Chat
    let write_channel = RwSignal::new(ChatChannel::Global);
    let linked_item = RwSignal::new(None);
    let (stored_messages, set_stored_messages, _) =
        use_session_storage::<Vec<ChatMessage>, JsonSerdeCodec>(CHAT_HISTORY_STORAGE_KEY);

    let send = Callback::new(move |(msg, character_id)| {
        if let Ok(content) = ChatContent::try_new(msg) {
            send(
                &ClientPostMessage {
                    channel: write_channel.get_untracked(),
                    content,
                    character_id,
                    linked_item: linked_item.read_untracked().as_ref().and_then(
                        |linked_item: &Arc<ItemSpecs>| {
                            // let mut item_specs = (**linked_item).clone();
                            // item_specs.signature = Default::default();

                            let serialized_item = LinkedItemBytes::try_new(
                                MsgpackSerdeCodec::encode(linked_item).ok()?,
                            )
                            .ok()?;

                            // Some((serialized_item, linked_item.signature.clone()))
                            Some(serialized_item)
                        },
                    ),
                }
                .into(),
            );
            linked_item.set(None);
        }
    });

    let chat_context = ChatContext {
        user_id: RwSignal::new(None),
        send,
        users_map: Default::default(),
        messages: RwSignal::new(normalize_messages(
            stored_messages.get_untracked(),
            CHAT_HISTORY_CAPACITY,
        )),
        set_stored_messages,
        pinned: Signal::derive(move || stored_pinned.get().unwrap_or(true)),
        set_pinned,
        // TODO: Store in storage
        minimized: RwSignal::new(true),
        opened,
        has_unread,
        selected_channels: RwSignal::new(HashSet::from([
            ChatChannel::Global,
            ChatChannel::Trade,
            ChatChannel::System,
        ])),
        write_channel,
        linked_item,
    };

    Effect::new({
        let chat_context = chat_context.clone();
        move |_| {
            if let Some(message) = message.get() {
                match handle_message(&chat_context, message) {
                    ControlFlow::Continue(_) => {}
                    ControlFlow::Break(_) => close(),
                }
            }
        }
    });

    provide_context(chat_context);

    view! { {children()} }
}

fn handle_message(chat_context: &ChatContext, message: ServerChatMessage) -> ControlFlow<()> {
    match message {
        ServerChatMessage::Connect(m) => {
            chat_context.user_id.set(Some(m.user_id));
            merge_messages(chat_context, m.history.into_iter().rev());
        }
        ServerChatMessage::Error(error_message) => {
            let toaster: Toasts = expect_context();
            show_toast(
                toaster,
                format!("Chat: {}", error_message.message),
                match error_message.error_type {
                    ErrorType::Server => ToastVariant::Error,
                    ErrorType::Chat => ToastVariant::Warning,
                },
            );
            if error_message.must_disconnect {
                return ControlFlow::Break(());
            }
        }
        ServerChatMessage::Broadcast(m) => {
            if push_message(chat_context, *m) && !chat_context.opened.get_untracked() {
                chat_context.has_unread.set(true);
            }
        }
        ServerChatMessage::WhisperFeedback(m) => {
            // TODO: Local users map
            if let Some(username) = m.target_username
                && !chat_context
                    .users_map
                    .read_untracked()
                    .contains_key(&m.target_user_id)
            {
                chat_context
                    .users_map
                    .write()
                    .insert(m.target_user_id, username);
            }
            push_message(chat_context, m.chat_message);
            chat_context
                .write_channel
                .set(ChatChannel::Whisper(m.target_user_id));
        }
    }
    ControlFlow::Continue(())
}

fn push_message(chat_context: &ChatContext, message: ChatMessage) -> bool {
    merge_messages(chat_context, std::iter::once(message))
}

fn merge_messages(
    chat_context: &ChatContext,
    incoming_messages: impl IntoIterator<Item = ChatMessage>,
) -> bool {
    let mut messages = chat_context.messages.read_untracked().clone();
    let mut changed = false;

    for message in incoming_messages {
        if let Some((user_id, username)) = message.user_id.zip(message.username.clone())
            && !chat_context
                .users_map
                .read_untracked()
                .contains_key(&user_id)
        {
            chat_context.users_map.write().insert(user_id, username);
        }

        if messages
            .iter()
            .any(|existing| message_key(existing) == message_key(&message))
        {
            continue;
        }

        messages.push(message);
        changed = true;
    }

    if changed {
        chat_context
            .messages
            .set(normalize_messages(messages, CHAT_HISTORY_CAPACITY));
        persist_messages(chat_context);
    }
    changed
}

fn normalize_messages(mut messages: Vec<ChatMessage>, capacity: usize) -> Vec<ChatMessage> {
    messages.sort_by_key(|message| message.sent_at);
    // Deduplicate between server history and local history
    let mut seen = HashSet::new();
    messages.retain(|message| seen.insert(message_key(message)));

    let excess = messages.len().saturating_sub(capacity);
    messages.drain(..excess);
    messages
}

fn message_key(message: &ChatMessage) -> (chrono::DateTime<chrono::Utc>, Option<UserId>) {
    (message.sent_at, message.user_id)
}

fn persist_messages(chat_context: &ChatContext) {
    chat_context
        .set_stored_messages
        .set(chat_context.messages.read_untracked().clone());
}
