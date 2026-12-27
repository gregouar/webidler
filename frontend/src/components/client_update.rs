use leptos::{prelude::*, wasm_bindgen::JsValue};
use shared::constants::DATA_VERSION;
use url::Url;

use crate::components::ui::{
    buttons::MenuButton,
    card::{Card, CardTitle},
};

const UPDATE_QUERY_PARAM: &str = "__client_update";
const UPDATE_ROUTE_PARAM: &str = "__client_route";

#[derive(Clone, Copy)]
pub struct ClientUpdate {
    status: RwSignal<Option<UpdateStatus>>,
    entry_path: StoredValue<Option<String>>,
}

#[derive(Clone, Copy, PartialEq)]
enum UpdateStatus {
    Reloading,
    RetryRequired,
}

impl Default for ClientUpdate {
    fn default() -> Self {
        Self::new()
    }
}

impl ClientUpdate {
    pub fn new() -> Self {
        Self {
            status: RwSignal::new(None),
            entry_path: StoredValue::new(restore_route()),
        }
    }

    pub fn pending(self) -> bool {
        self.status.get().is_some()
    }

    pub fn check(self, server_version: &str) -> bool {
        if self.status.get_untracked().is_some() {
            return false;
        }
        if server_version == DATA_VERSION {
            return true;
        }

        self.reload(false);
        false
    }

    fn reload(self, manually: bool) {
        self.status.set(Some(UpdateStatus::Reloading));
        if reload_page(self.entry_path.get_value().as_deref(), manually).is_none() {
            self.status.set(Some(UpdateStatus::RetryRequired));
        }
    }
}

fn restore_route() -> Option<String> {
    let mut url = Url::parse(&window().location().href().ok()?).ok()?;
    let entry_path = url.path().to_owned();
    let mut route = None;
    let mut query_pairs = Vec::new();
    for (key, value) in url.query_pairs() {
        if key == UPDATE_ROUTE_PARAM {
            route = Some(value.into_owned());
        } else {
            query_pairs.push((key.into_owned(), value.into_owned()));
        }
    }

    if let Some(route) = route.filter(|path| path.starts_with('/')) {
        url.set_path(&route);
        url.query_pairs_mut().clear().extend_pairs(query_pairs);
        let _ = window().history().and_then(|history| {
            history.replace_state_with_url(&JsValue::NULL, "", Some(url.as_str()))
        });
    }

    Some(entry_path)
}

fn reload_page(entry_path: Option<&str>, manually: bool) -> Option<()> {
    let location = window().location();
    let mut url = Url::parse(&location.href().ok()?).ok()?;
    let mut query_pairs = Vec::new();
    for (key, value) in url.query_pairs() {
        if key == UPDATE_QUERY_PARAM {
            // The marker survives navigation even when session storage is disabled.
            if !manually
                && value
                    .split_once(':')
                    .is_some_and(|(version, _)| version == DATA_VERSION)
            {
                return None;
            }
        } else if key != UPDATE_ROUTE_PARAM {
            query_pairs.push((key.into_owned(), value.into_owned()));
        }
    }

    // Reload the document that served the app. Static hosts may not serve client-side routes.
    if let Some(entry_path) = entry_path.filter(|path| *path != url.path()) {
        query_pairs.push((UPDATE_ROUTE_PARAM.into(), url.path().into()));
        url.set_path(entry_path);
    }
    query_pairs.push((
        UPDATE_QUERY_PARAM.into(),
        format!("{DATA_VERSION}:{}", js_sys::Date::now()),
    ));
    url.query_pairs_mut().clear().extend_pairs(query_pairs);
    location.replace(url.as_str()).ok()
}

#[component]
pub fn ClientUpdateScreen(client_update: ClientUpdate) -> impl IntoView {
    let retry_required = move || client_update.status.get() == Some(UpdateStatus::RetryRequired);

    view! {
        <main class="flex min-h-screen w-full items-center justify-center p-4">
            <Card class="w-full max-w-sm">
                <div class="flex flex-col items-center gap-3 p-4 text-center">
                    <CardTitle>"Game Client Update"</CardTitle>
                    <p class="text-sm text-zinc-300" role="status">
                        {move || {
                            if retry_required() {
                                "The server is running a different game version. Try to refresh your browser."
                            } else {
                                "Downloading the latest game client…"
                            }
                        }}
                    </p>
                    <Show when=retry_required>
                        <MenuButton on:click=move |_| {
                            client_update.reload(true)
                        }>"Retry"</MenuButton>
                    </Show>
                </div>
            </Card>
        </main>
    }
}
