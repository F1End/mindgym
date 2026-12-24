use leptos::prelude::*;
use leptos_router::components::{Route, Router, Routes, A};
use leptos_router::path;

use crate::components::home::Home;
use crate::components::settings_form::SettingsPage;
use crate::play::PlayPage;

/// URL prefix the app is served under.
///
/// Set at compile time via the `APP_BASE` environment variable, e.g.
/// `APP_BASE=/my-repo` for GitHub Pages project sites. When unset (local
/// `trunk serve`, or a root/custom-domain deployment) the prefix is empty.
/// Must start with `/` and have no trailing slash.
pub const BASE: &str = match option_env!("APP_BASE") {
    Some(base) => base,
    None => "",
};

#[component]
pub fn App() -> impl IntoView {
    view! {
        <Router base=BASE>
            <Routes fallback=|| view! { <NotFound/> }>
                <Route path=path!("/") view=Home/>
                <Route path=path!("/configure/:game") view=SettingsPage/>
                <Route path=path!("/play/:game") view=PlayPage/>
            </Routes>
        </Router>
    }
}

#[component]
fn NotFound() -> impl IntoView {
    view! {
        <main class="page narrow">
            <h1>"Page not found"</h1>
            <p><A href="/">"Back to the games"</A></p>
        </main>
    }
}
