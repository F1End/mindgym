use std::sync::Arc;

use engine::{parse_config, ConfigError, GameKind, SubtypeSpec};
use leptos::prelude::*;
use leptos_router::components::A;
use leptos_router::hooks::{use_navigate, use_params_map, use_query_map};
use leptos_router::NavigateOptions;

use crate::components::row_editor::{form_from_config, RowEditor, RowState};
use crate::presets;
use crate::url::{encode_pairs, pairs_from_query};

#[component]
pub fn SettingsPage() -> impl IntoView {
    let params = use_params_map();
    view! {
        {move || {
            let game = params.read().get("game").unwrap_or_default();
            match game.parse::<GameKind>() {
                Ok(game) => view! { <SettingsForm game=game/> }.into_any(),
                Err(_) => view! {
                    <main class="page narrow">
                        <h1>"Unknown game"</h1>
                        <p><A href="/">"Back to the games"</A></p>
                    </main>
                }
                .into_any(),
            }
        }}
    }
}

#[component]
fn SettingsForm(game: GameKind) -> impl IntoView {
    let query = use_query_map();
    let query_pairs = query
        .read()
        .latest_values()
        .map(|(key, value)| (key.to_string(), value.to_string()))
        .collect::<Vec<_>>();

    let initial_config = parse_config(game.as_str(), &query_pairs).ok();
    let initial_banner = parse_config(game.as_str(), &query_pairs)
        .err()
        .and_then(|error| match error {
            ConfigError::NoSubtypesEnabled => None,
            other => Some(other.to_string()),
        });

    let rows = Arc::new(
        engine::subtypes(game)
            .iter()
            .map(|spec| (spec, RwSignal::new(RowState::defaults(spec))))
            .collect::<Vec<_>>(),
    );
    let initial_rows = form_from_config(game, initial_config.as_ref());
    for ((_, signal), state) in rows.iter().zip(initial_rows) {
        signal.set(state);
    }

    let duration = RwSignal::new(
        initial_config
            .as_ref()
            .map(|config| config.duration.as_secs().to_string())
            .unwrap_or_else(|| "60".to_string()),
    );
    let tries = RwSignal::new(
        initial_config
            .as_ref()
            .map(|config| match config.tries {
                engine::Tries::Limited(n) => n.to_string(),
                engine::Tries::Unlimited => "0".to_string(),
            })
            .unwrap_or_else(|| "1".to_string()),
    );
    let banner = RwSignal::new(initial_banner);

    let rows_for_validation = Arc::clone(&rows);
    let validation = Memo::new(move |_| {
        let mut pairs = Vec::new();
        for &(spec, state) in rows_for_validation.iter() {
            let row = state.get();
            if row.enabled {
                pairs.extend(row.encoded_pairs(spec));
            }
        }
        pairs.push(("tries".to_string(), tries.get()));
        pairs.push(("duration".to_string(), duration.get()));
        parse_config(game.as_str(), &pairs)
    });

    let rows_for_errors = Arc::clone(&rows);
    let error_messages = Signal::derive(move || {
        let error = validation.get().err();
        let row_messages = rows_for_errors
            .iter()
            .map(|(spec, _)| row_error(spec, error.as_ref()))
            .collect::<Vec<_>>();
        let global_message = error.as_ref().and_then(global_error);
        (row_messages, global_message)
    });

    let navigate = use_navigate();
    let start = move || {
        let Ok(config) = validation.get_untracked() else {
            return;
        };
        let query = encode_pairs(&config.to_query_pairs());
        navigate(
            &format!("/play/{}?{}", game.as_str(), query),
            NavigateOptions::default(),
        );
    };

    let rows_for_presets = Arc::clone(&rows);
    let apply_preset: Arc<dyn Fn(&str) + Send + Sync> = Arc::new(move |query: &str| {
        let pairs = pairs_from_query(query);
        match parse_config(game.as_str(), &pairs) {
            Ok(config) => {
                let states = form_from_config(game, Some(&config));
                for ((_, signal), state) in rows_for_presets.iter().zip(states) {
                    signal.set(state);
                }
                duration.set(config.duration.as_secs().to_string());
                tries.set(match config.tries {
                    engine::Tries::Limited(n) => n.to_string(),
                    engine::Tries::Unlimited => "0".to_string(),
                });
                banner.set(None);
            }
            Err(error) => banner.set(Some(error.to_string())),
        }
    });

    let start_href = Signal::derive(move || {
        validation.get().ok().map(|config| {
            format!(
                "/play/{}?{}",
                game.as_str(),
                encode_pairs(&config.to_query_pairs())
            )
        })
    });

    view! {
        <main class="page settings">
            <header class="settings-header">
                <A href="/" attr:class="back-link">"← Games"</A>
                <h1>{game.title()}</h1>
                <p>"Enable the exercise types you want, set their ranges, then start."</p>
            </header>

            <section class="presets" aria-label="Presets">
                <span class="presets-label">"Presets:"</span>
                {presets::for_game(game).iter().map(|preset| {
                    let query = preset.query;
                    let apply_click = Arc::clone(&apply_preset);
                    view! {
                        <button
                            type="button"
                            class="button secondary compact"
                            on:click=move |_| apply_click(query)
                        >
                            {preset.name}
                        </button>
                    }
                }).collect_view()}
            </section>

            {move || banner.get().map(|message| view! {
                <p class="banner-error" role="alert">{message}</p>
            })}

            <form class="settings-form" on:submit=move |event| {
                event.prevent_default();
                start();
            }>
                <div class="row-list">
                    {rows.iter().enumerate().map(|(index, (spec, state))| {
                        let spec = *spec;
                        let row_error_signal = Signal::derive(move || {
                            error_messages.get().0.get(index).cloned().flatten()
                        });
                        view! {
                            <RowEditor spec=spec state=*state error=row_error_signal/>
                        }
                    }).collect_view()}
                </div>

                <div class="global-settings">
                    <label class="global-field">
                        <span>"Duration (seconds, 5–600)"</span>
                        <input
                            type="text"
                            inputmode="numeric"
                            autocomplete="off"
                            prop:value=move || duration.get()
                            on:input=move |event| duration.set(event_target_value(&event))
                        />
                    </label>
                    <label class="global-field">
                        <span>"Tries per question (0 = unlimited, max 100)"</span>
                        <input
                            type="text"
                            inputmode="numeric"
                            autocomplete="off"
                            prop:value=move || tries.get()
                            on:input=move |event| tries.set(event_target_value(&event))
                        />
                    </label>
                </div>

                {move || error_messages.get().1.map(|message| view! {
                    <p class="banner-error" role="alert">{message}</p>
                })}

                <div class="settings-actions">
                    {move || match start_href.get() {
                        Some(href) => view! {
                            <A href=href attr:class="button primary">"Start"</A>
                        }.into_any(),
                        None => view! {
                            <button type="submit" class="button primary" disabled>"Start"</button>
                        }.into_any(),
                    }}
                    <p class="url-preview">
                        "Shareable URL: " <code>{move || start_href.get().unwrap_or_default()}</code>
                    </p>
                </div>
            </form>
        </main>
    }
}

fn row_error(spec: &SubtypeSpec, error: Option<&ConfigError>) -> Option<String> {
    let error = error?;
    let id = spec.id.as_str();
    let mut messages = Vec::new();
    match error {
        ConfigError::InvalidRange { field, .. } => {
            if field == id || field.starts_with(&format!("{id}.")) {
                messages.push(error.to_string());
            }
        }
        ConfigError::InvalidTarget { subtype, .. }
        | ConfigError::UnsupportedRangeTarget { subtype }
        | ConfigError::NoValidQuestions { subtype } => {
            if subtype.as_str() == id {
                messages.push(error.to_string());
            }
        }
        ConfigError::InvalidFlag { key } => {
            if key == id || key.starts_with(&format!("{id}_")) {
                messages.push(error.to_string());
            }
        }
        ConfigError::UnknownGameType(_) => messages.push(error.to_string()),
        _ => {}
    }
    if messages.is_empty() {
        None
    } else {
        Some(messages.join("; "))
    }
}

fn global_error(error: &ConfigError) -> Option<String> {
    match error {
        ConfigError::NoSubtypesEnabled
        | ConfigError::InvalidDuration(_)
        | ConfigError::InvalidTries(_)
        | ConfigError::DuplicateParameter(_)
        | ConfigError::InvalidSeed(_)
        | ConfigError::UnknownGameType(_) => Some(error.to_string()),
        _ => None,
    }
}
