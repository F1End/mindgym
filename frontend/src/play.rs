use std::sync::{Arc, Mutex};

use engine::{create_game, parse_config, ConfigError};
use leptos::prelude::*;
use leptos_router::components::A;
use leptos_router::hooks::{use_params_map, use_query_map};

use crate::components::play_screen::PlayScreen;
use crate::seed;

#[component]
pub fn PlayPage() -> impl IntoView {
    let params = use_params_map();
    let query = use_query_map();

    let game_type = params.read().get("game").unwrap_or_default();
    let query_pairs = query
        .read()
        .latest_values()
        .map(|(key, value)| (key.to_string(), value.to_string()))
        .collect::<Vec<_>>();

    match parse_config(&game_type, &query_pairs) {
        Ok(config) => {
            let seed = seed::from_query(&query_pairs).unwrap_or_else(seed::generate);
            match create_game(config.clone(), seed) {
                Ok(game) => {
                    let game = Arc::new(Mutex::new(game));
                    view! { <PlayScreen config=config game=game/> }.into_any()
                }
                Err(error) => view! {
                    <ConfigErrorPage game=game_type error=error/>
                }
                .into_any(),
            }
        }
        Err(error) => view! {
            <ConfigErrorPage game=game_type error=error/>
        }
        .into_any(),
    }
}

#[component]
fn ConfigErrorPage(game: String, error: ConfigError) -> impl IntoView {
    let configure_href = format!("/configure/{game}");
    view! {
        <main class="page narrow">
            <h1>"Invalid game configuration"</h1>
            <p class="input-error" role="alert">{error.to_string()}</p>
            <p><A href=configure_href attr:class="button secondary">"Change settings"</A></p>
            <p><A href="/">"Back to the games"</A></p>
        </main>
    }
}
