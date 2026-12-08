use leptos::mount::mount_to_body;
use leptos::web_sys;

use frontend::app::App;

fn main() {
    console_error_panic_hook::set_once();
    if let Some(loading_page) = web_sys::window()
        .and_then(|window| window.document())
        .and_then(|document| document.get_element_by_id("loading-page"))
    {
        loading_page.remove();
    }
    mount_to_body(App);
}
