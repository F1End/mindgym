use engine::GameConfig;
use leptos::prelude::*;
use leptos_router::components::A;

#[component]
pub fn StartScreen(config: GameConfig, share_url: String, on_start: Callback<()>) -> impl IntoView {
    let configure_href = format!("/configure/{}", config.game.as_str());
    view! {
        <section class="start-screen">
            <h2>{config.game.title()}</h2>
            <p class="summary">{config.summary()}</p>
            <div class="start-actions">
                <button type="button" class="button primary" on:click=move |_| on_start.run(())>
                    "Start"
                </button>
                <A href=configure_href attr:class="button secondary">"Change settings"</A>
            </div>
            <p class="share-line">
                "Share: " <code>{share_url}</code>
            </p>
        </section>
    }
}
