use engine::{GameConfig, GameState};
use leptos::prelude::*;
use leptos_router::components::A;

#[component]
pub fn Results(
    config: GameConfig,
    state: GameState,
    share_url: String,
    on_again: Callback<()>,
) -> impl IntoView {
    let configure_href = format!("/configure/{}", config.game.as_str());
    let elapsed = format_duration(state.elapsed);
    view! {
        <section class="results">
            <h2>"Time's up"</h2>
            <p class="final-score">"Score: " <strong>{state.score}</strong></p>
            <dl class="stats">
                <div><dt>"Questions attempted"</dt><dd>{state.questions_attempted}</dd></div>
                <div><dt>"Correct"</dt><dd>{state.questions_correct}</dd></div>
                <div><dt>"Incorrect"</dt><dd>{state.questions_incorrect}</dd></div>
                <div><dt>"Skipped"</dt><dd>{state.questions_skipped}</dd></div>
                <div><dt>"First-try correct"</dt><dd>{state.first_try_correct}</dd></div>
                <div><dt>"Total guesses"</dt><dd>{state.total_guesses}</dd></div>
                <div><dt>"Elapsed"</dt><dd>{elapsed}</dd></div>
            </dl>
            <div class="results-actions">
                <button type="button" class="button primary" on:click=move |_| on_again.run(())>
                    "Play again"
                </button>
                <A href=configure_href attr:class="button secondary">"Change settings"</A>
            </div>
            <p class="share-line">
                "Share: " <code>{share_url}</code>
            </p>
        </section>
    }
}

fn format_duration(duration: std::time::Duration) -> String {
    let secs = duration.as_secs();
    format!("{}:{:02}", secs / 60, secs % 60)
}
