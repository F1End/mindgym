use std::borrow::Cow;

use leptos::prelude::*;
use leptos_router::components::{Route, Router, Routes, A};
use leptos_router::path;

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
        <Router base=Some(Cow::Borrowed(BASE))>
            <Routes fallback=|| view! { <NotFound/> }>
                <Route path=path!("/") view=Home/>
                <Route path=path!("/play/:game") view=PlayPage/>
            </Routes>
        </Router>
    }
}

#[component]
fn Home() -> impl IntoView {
    view! {
        <main class="page home">
            <header class="home-header">
                <h1>"mindgym"</h1>
                <p>"Fast, focused skill drills. Pick a preset and play."</p>
            </header>

            <section class="game-grid" aria-label="Game presets">
                <article class="game-card">
                    <h2>"Arithmetic"</h2>
                    <p>"Add and multiply quickly. Operand ranges are encoded in the URL."</p>
                    <div class="preset-links">
                        <A href="/play/arithmetic?add=99-999&mul=10-99&duration=60">
                            "Standard · 60s"
                        </A>
                        <A href="/play/arithmetic?add=10-99&mul=2-20&duration=60">
                            "Easy · 60s"
                        </A>
                        <A href="/play/arithmetic?add=10-99&mul=2-20&duration=30">
                            "Easy · 30s"
                        </A>
                    </div>
                </article>

                <article class="game-card">
                    <h2>"Bayes"</h2>
                    <p>"Natural-frequency probability questions answered as a whole percentage."</p>
                    <div class="preset-links">
                        <A href="/play/bayes?duration=60">"Standard · 60s"</A>
                        <A href="/play/bayes?duration=30">"Short · 30s"</A>
                    </div>
                </article>

                <article class="game-card">
                    <h2>"Linear Algebra"</h2>
                    <p>"Compute the length of a vector. MVP questions have exact integer norms."</p>
                    <div class="preset-links">
                        <A href="/play/linear-algebra?dimension=2&duration=60">
                            "2D · 60s"
                        </A>
                        <A href="/play/linear-algebra?dimension=3&duration=60">
                            "3D · 60s"
                        </A>
                    </div>
                </article>
            </section>

            <footer class="home-footer">
                <p>
                    "Every game is a static, shareable URL. Add "
                    <code>"&seed=42"</code>
                    " to reproduce an exact question sequence."
                </p>
            </footer>
        </main>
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
