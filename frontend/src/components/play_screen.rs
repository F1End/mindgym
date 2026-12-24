use std::sync::{Arc, Mutex};

use engine::{
    create_game, hint_for, AnswerResult, Game, GameConfig, GameError, GameStatus, Prompt, Question,
    TriesLeft,
};
use leptos::html;
use leptos::prelude::*;
use leptos_router::components::A;

use crate::clock;
use crate::components::hint_panel::HintPanel;
use crate::components::results::Results;
use crate::components::start_screen::StartScreen;
use crate::input::{has_digit, sanitize_numeric_input};
use crate::seed;

#[component]
pub fn PlayScreen(config: GameConfig, game: Arc<Mutex<Box<dyn Game>>>) -> impl IntoView {
    let state = RwSignal::new(game.lock().expect("game lock poisoned").state());
    let question = RwSignal::new(
        game.lock()
            .expect("game lock poisoned")
            .current_question()
            .cloned(),
    );
    let answer = RwSignal::new(String::new());
    let message = RwSignal::new(None::<(bool, String)>);
    let interval = RwSignal::new(None::<IntervalHandle>);
    let input_ref = NodeRef::<html::Input>::new();

    let allow_decimal = config.game == engine::GameKind::LinearAlgebra;
    let share_url = web_sys::window()
        .and_then(|window| window.location().href().ok())
        .unwrap_or_default();
    let configure_href = format!(
        "/configure/{}?{}",
        config.game.as_str(),
        crate::url::encode_pairs(&config.to_query_pairs())
    );

    let stop_timer = move || {
        if let Some(handle) = interval.get_untracked() {
            handle.clear();
            interval.set(None);
        }
    };

    let focus_later = move || {
        let field = input_ref;
        set_timeout(
            move || {
                if let Some(input) = field.get() {
                    input.focus().ok();
                }
            },
            std::time::Duration::ZERO,
        );
    };

    let begin = {
        let game = Arc::clone(&game);
        Arc::new(move || {
            stop_timer();
            let now = clock::now();
            let (new_state, new_question) = {
                let mut game = game.lock().expect("game lock poisoned");
                game.start(now);
                (game.state(), game.current_question().cloned())
            };
            state.set(new_state);
            question.set(new_question);
            answer.set(String::new());
            message.set(None);

            let tick_game = Arc::clone(&game);
            let tick_interval = interval;
            let handle = set_interval_with_handle(
                move || {
                    let now = clock::now();
                    let (new_state, new_question) = {
                        let mut game = tick_game.lock().expect("game lock poisoned");
                        let new_state = game.tick(now);
                        (new_state, game.current_question().cloned())
                    };
                    let finished = new_state.status == GameStatus::Finished;
                    state.set(new_state);
                    question.set(new_question);
                    if finished {
                        if let Some(handle) = tick_interval.get_untracked() {
                            handle.clear();
                            tick_interval.set(None);
                        }
                    }
                },
                std::time::Duration::from_millis(100),
            )
            .expect("failed to start game timer");
            interval.set(Some(handle));
            focus_later();
        })
    };

    let submit = {
        let game = Arc::clone(&game);
        Arc::new(move || {
            let raw = answer.get_untracked();
            if !has_digit(&raw) {
                message.set(Some((false, "Enter a number first.".to_string())));
                return;
            }

            let now = clock::now();
            let result = game
                .lock()
                .expect("game lock poisoned")
                .submit_answer(&raw, now);
            match result {
                Ok(AnswerResult::Correct { first_try }) => {
                    message.set(Some((
                        true,
                        if first_try {
                            "Correct!".to_string()
                        } else {
                            "Correct on retry.".to_string()
                        },
                    )));
                }
                Ok(AnswerResult::Incorrect { tries_left }) => {
                    let text = match tries_left {
                        TriesLeft::Limited(n) => format!("Not quite. {n} tries left."),
                        TriesLeft::Unlimited => "Not quite. Try again.".to_string(),
                    };
                    message.set(Some((false, text)));
                }
                Ok(AnswerResult::Exhausted { correct_answer }) => {
                    message.set(Some((
                        false,
                        format!("Out of tries. Correct answer: {correct_answer}"),
                    )));
                }
                Err(GameError::InvalidAnswerFormat(_)) => {
                    message.set(Some((false, "Enter a valid number.".to_string())));
                    return;
                }
                Err(error) => {
                    message.set(Some((false, error.to_string())));
                    return;
                }
            }

            answer.set(String::new());
            let (new_state, new_question) = {
                let game = game.lock().expect("game lock poisoned");
                (game.state(), game.current_question().cloned())
            };
            let finished = new_state.status == GameStatus::Finished;
            state.set(new_state);
            question.set(new_question);
            stop_timer();
            if finished {
                message.set(None);
            } else {
                focus_later();
            }
        })
    };

    let skip = {
        let game = Arc::clone(&game);
        Arc::new(move || {
            let now = clock::now();
            match game.lock().expect("game lock poisoned").skip(now) {
                Ok(result) => {
                    message.set(Some((
                        false,
                        format!("Skipped. Correct answer: {}", result.correct_answer),
                    )));
                    answer.set(String::new());
                    let (new_state, new_question) = {
                        let game = game.lock().expect("game lock poisoned");
                        (game.state(), game.current_question().cloned())
                    };
                    let finished = new_state.status == GameStatus::Finished;
                    state.set(new_state);
                    question.set(new_question);
                    stop_timer();
                    if finished {
                        message.set(None);
                    } else {
                        focus_later();
                    }
                }
                Err(error) => message.set(Some((false, error.to_string()))),
            }
        })
    };

    let again = {
        let config = config.clone();
        let begin_for_again = Arc::clone(&begin);
        Arc::new(move || {
            stop_timer();
            match create_game(config.clone(), seed::generate()) {
                Ok(new_game) => {
                    *game.lock().expect("game lock poisoned") = new_game;
                    begin_for_again();
                }
                Err(error) => message.set(Some((false, error.to_string()))),
            }
        })
    };

    let begin_for_start = Arc::clone(&begin);
    let start_callback = Callback::new(move |_| begin_for_start());
    let again_for_results = Arc::clone(&again);
    let again_callback = Callback::new(move |_| again_for_results());

    on_cleanup(stop_timer);

    view! {
        <main class="page play">
            <header class="play-header">
                <A href="/" attr:class="back-link">"← Games"</A>
                <span class="play-title">{config.game.title()}</span>
                <span class="play-score">"Score: " <strong>{move || state.get().score}</strong></span>
                <span class="play-timer">{move || format_duration(state.get().remaining)}</span>
                <span class="play-tries">{move || format_tries(state.get().tries_left)}</span>
                <A href=configure_href.clone() attr:class="settings-link">"Settings"</A>
            </header>

            <p class="summary">{config.summary()}</p>

            {move || {
                let current = state.get();
                match current.status {
                    GameStatus::NotStarted => view! {
                        <StartScreen config=config.clone() share_url=share_url.clone() on_start=start_callback/>
                    }.into_any(),
                    GameStatus::Finished => view! {
                        <Results config=config.clone() state=current share_url=share_url.clone() on_again=again_callback/>
                    }.into_any(),
                    GameStatus::Running => {
                        let current_question = question.get();
                        let submit_form = Arc::clone(&submit);
                        let skip_click = Arc::clone(&skip);
                        view! {
                            <section class="question-card">
                                <p class="prompt">
                                    {current_question.as_ref().map(format_prompt).unwrap_or_default()}
                                </p>

                                {move || message.get().map(|(ok, text)| view! {
                                    <p class="feedback" class:correct=ok class:wrong=!ok role="status">{text}</p>
                                })}

                                <form class="answer-form" on:submit=move |event| {
                                    event.prevent_default();
                                    submit_form();
                                }>
                                    <div class="answer-row">
                                        <label class="visually-hidden" for="answer">"Your answer"</label>
                                        <input
                                            node_ref=input_ref
                                            id="answer"
                                            type="text"
                                            inputmode=if allow_decimal { "decimal" } else { "numeric" }
                                            autocomplete="off"
                                            autofocus
                                            placeholder="Answer"
                                            prop:value=move || answer.get()
                                            on:input=move |event| {
                                                let raw = event_target_value(&event);
                                                answer.set(sanitize_numeric_input(&raw, allow_decimal));
                                            }
                                        />
                                        {move || {
                                            if question.get().as_ref().is_some_and(|q| q.answer_may_be_negative) {
                                                view! {
                                                    <button
                                                        type="button"
                                                        class="button secondary sign-toggle"
                                                        aria-label="Toggle negative sign"
                                                        on:click=move |_| {
                                                            answer.update(|value| {
                                                                if let Some(rest) = value.strip_prefix('-') {
                                                                    *value = rest.to_string();
                                                                } else if !value.is_empty() {
                                                                    *value = format!("-{value}");
                                                                } else {
                                                                    *value = "-".to_string();
                                                                }
                                                            });
                                                            if let Some(input) = input_ref.get() {
                                                                input.focus().ok();
                                                            }
                                                        }
                                                    >"±"</button>
                                                }.into_any()
                                            } else {
                                                ().into_any()
                                            }
                                        }}
                                        <button type="submit" class="button primary">"Submit"</button>
                                        <button type="button" class="button secondary" on:click=move |_| skip_click()>"Skip"</button>
                                    </div>
                                </form>

                                {move || {
                                    let current_question = question.get()?;
                                    let hint = hint_for(current_question.subtype)?;
                                    Some(view! { <HintPanel hint=*hint/> })
                                }}
                            </section>
                        }.into_any()
                    }
                }
            }}
        </main>
    }
}

fn format_prompt(question: &Question) -> String {
    match &question.prompt {
        Prompt::Arithmetic { left, operator, right } => {
            format!("{} {} {} = ?", left, operator.symbol(), right)
        }
        Prompt::Bayes {
            population,
            with_condition,
            true_positives,
            false_positives,
            without_condition: _,
        } => format!(
            "Of {population} people, {with_condition} have a condition. {true_positives} of the sick people test positive; {false_positives} of the healthy people test positive. Of everyone who tests positive, what percentage have the condition?"
        ),
        Prompt::VectorLength { components } => {
            let values = components
                .iter()
                .map(|value| value.to_string())
                .collect::<Vec<_>>()
                .join(", ");
            format!("What is the length of v = ({values})?")
        }
    }
}

fn format_tries(tries: TriesLeft) -> String {
    match tries {
        TriesLeft::Limited(n) => format!("{n} tries left"),
        TriesLeft::Unlimited => "Unlimited tries".to_string(),
    }
}

fn format_duration(duration: std::time::Duration) -> String {
    let secs = duration.as_secs();
    format!("{}:{:02}", secs / 60, secs % 60)
}
