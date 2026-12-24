use engine::GameKind;
use leptos::prelude::*;
use leptos_router::components::A;

#[component]
pub fn Home() -> impl IntoView {
    view! {
        <main class="page home">
            <header class="home-header">
                <h1>"mindgym"</h1>
                <p>"Fast, focused skill drills. Choose a game and tune every exercise type."</p>
            </header>

            <section class="game-grid" aria-label="Games">
                {GameKind::ALL.iter().map(|game| {
                    view! {
                        <article class="game-card">
                            <h2>{game.title()}</h2>
                            <p>{game_description(*game)}</p>
                            <div class="preset-links">
                                <A href=format!("/configure/{}", game.as_str()) attr:class="button secondary">
                                    "Configure"
                                </A>
                            </div>
                        </article>
                    }
                }).collect_view()}
            </section>

            <footer class="home-footer">
                <p>"Every configuration is a shareable URL. Add " <code>"&seed=42"</code> " to reproduce a question sequence."</p>
            </footer>
        </main>
    }
}

fn game_description(game: GameKind) -> &'static str {
    match game {
        GameKind::Arithmetic => "Add, subtract, multiply, and divide with custom operand ranges.",
        GameKind::Bayes => {
            "Natural-frequency probability questions answered as a whole percentage."
        }
        GameKind::LinearAlgebra => "Exact integer vector lengths in 2D and 3D.",
    }
}
