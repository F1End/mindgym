use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use engine::{
    create_game, parse_config, Answer, ArithmeticOp, ConfigError, Game, GameConfig, GameError,
    GameStatus, Prompt,
};
use leptos::html;
use leptos::prelude::*;
use leptos_router::components::A;
use leptos_router::hooks::{use_params_map, use_query_map};

use crate::{clock, input, seed};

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
                    let game = Rc::new(RefCell::new(game));
                    view! { <GameScreen config=config game=game/> }.into_any()
                }
                Err(error) => view! { <ConfigErrorPage error=error/> }.into_any(),
            }
        }
        Err(error) => view! { <ConfigErrorPage error=error/> }.into_any(),
    }
}

#[component]
fn ConfigErrorPage(error: ConfigError) -> impl IntoView {
    view! {
        <main class="page narrow">
            <h1>"Invalid game configuration"</h1>
            <p class="input-error" role="alert">{error.to_string()}</p>
            <p><A href="/">"Back to the games"</A></p>
        </main>
    }
}

#[derive(Debug, Clone)]
struct Feedback {
    correct: bool,
    expected: Answer,
}

#[component]
fn GameScreen(config: GameConfig, game: Rc<RefCell<Box<dyn Game>>>) -> impl IntoView {
    let state = RwSignal::new(game.borrow().state());
    let question = RwSignal::new(game.borrow().current_question().cloned());
    let answer = RwSignal::new(String::new());
    let feedback = RwSignal::new(None::<Feedback>);
    let message = RwSignal::new(None::<String>);
    let interval = RwSignal::new(None::<IntervalHandle>);
    let input_ref = NodeRef::<html::Input>::new();

    let allow_decimal = matches!(&config, GameConfig::LinearAlgebra(_));
    let input_mode = if allow_decimal { "decimal" } else { "numeric" };
    let title = config.title();
    let summary = config.summary();
    let config_for_again = config.clone();
    let share_url = web_sys::window()
        .and_then(|window| window.location().href().ok())
        .unwrap_or_default();

    let begin: Rc<dyn Fn()> = {
        let game = game.clone();

        Rc::new(move || {
            stop_interval(interval);

            let now = clock::now();
            let (new_state, new_question) = {
                let mut game = game.borrow_mut();
                game.start(now);
                (game.state(), game.current_question().cloned())
            };

            state.set(new_state);
            question.set(new_question);
            answer.set(String::new());
            feedback.set(None);
            message.set(None);

            if let Some(input) = input_ref.get() {
                input.set_value("");
            }

            let tick_game = game.clone();
            let tick_interval = interval;
            let handle = set_interval_with_handle(
                move || {
                    let now = clock::now();
                    let (new_state, new_question) = {
                        let mut game = tick_game.borrow_mut();
                        let new_state = game.tick(now);
                        (new_state, game.current_question().cloned())
                    };

                    let finished = new_state.status == GameStatus::Finished;
                    state.set(new_state);
                    question.set(new_question);

                    if finished {
                        stop_interval(tick_interval);
                    }
                },
                Duration::from_millis(100),
            )
            .ok();

            interval.set(handle);
            schedule_focus(input_ref);
        })
    };

    let begin_button = begin.clone();

    let play_again: Rc<dyn Fn()> = {
        let game = game.clone();
        let begin = begin.clone();

        Rc::new(move || {
            let new_seed = seed::generate();
            if let Ok(new_game) = create_game(config_for_again.clone(), new_seed) {
                stop_interval(interval);
                *game.borrow_mut() = new_game;
                begin();
            }
        })
    };

    let on_input: Rc<dyn Fn(leptos::ev::Event)> = {
        Rc::new(move |event| {
            let raw = event_target_value(&event);
            let cleaned = input::sanitize_numeric_input(&raw, allow_decimal);

            if cleaned != raw {
                if let Some(input) = input_ref.get() {
                    input.set_value(&cleaned);
                }
            }

            answer.set(cleaned);
            feedback.set(None);
            message.set(None);
        })
    };

    let submit: Rc<dyn Fn(leptos::ev::SubmitEvent)> = {
        let game = game.clone();

        Rc::new(move |event| {
            event.prevent_default();

            let raw = answer.get();
            if !input::has_digit(&raw) {
                message.set(Some("Enter a number first.".to_string()));
                focus_input(&input_ref);
                return;
            }

            let now = clock::now();
            let (result, current_state, current_question) = {
                let mut game = game.borrow_mut();
                let result = game.submit_answer(&raw, now);
                (result, game.state(), game.current_question().cloned())
            };

            match result {
                Ok(result) => {
                    state.set(result.state);
                    question.set(result.next_question);
                    feedback.set(Some(Feedback {
                        correct: result.correct,
                        expected: result.expected,
                    }));
                    message.set(None);
                    answer.set(String::new());

                    if let Some(input) = input_ref.get() {
                        input.set_value("");
                        let _ = input.focus();
                    }
                }
                Err(GameError::InvalidAnswerFormat(_)) => {
                    message.set(Some(
                        "Use digits only, with an optional leading - and one decimal point."
                            .to_string(),
                    ));
                    focus_input(&input_ref);
                }
                Err(GameError::SubmittedAfterEndTime | GameError::GameAlreadyFinished) => {
                    state.set(current_state);
                    question.set(current_question);
                    feedback.set(None);
                    message.set(Some("Time is up.".to_string()));
                    stop_interval(interval);
                }
                Err(GameError::GameNotStarted) => {
                    message.set(Some("Press Start to begin.".to_string()));
                }
                Err(GameError::NoCurrentQuestion) => {
                    message.set(Some("No question is available.".to_string()));
                }
            }
        })
    };

    on_cleanup(move || stop_interval(interval));

    view! {
        <main class="page game-page">
            <header class="game-header">
                <div>
                    <A href="/" attr:class="back-link">"← Games"</A>
                    <h1>{title}</h1>
                </div>
                <div class="timer" aria-label="Time remaining">
                    {move || format_remaining(state.get().remaining)}
                </div>
            </header>

            <div class="message-slot" role="alert" aria-live="assertive">
                {move || message.get()}
            </div>

            <section class="start-panel panel" class:hidden=move || state.get().status != GameStatus::NotStarted>
                <p class="eyebrow">"Ready"</p>
                <h2>{title}</h2>
                <p class="config-summary">{summary}</p>
                <button class="primary" type="button" on:click=move |_| begin_button()>
                    "Start"
                </button>
            </section>

            <section class="play-panel" class:hidden=move || state.get().status != GameStatus::Running>
                <div class="question" aria-live="polite">
                    {move || question.get().map(|question| view! { <PromptView prompt=question.prompt/> })}
                </div>

                <form class="answer-form" on:submit=move |event| submit(event)>
                    <label class="visually-hidden" for="answer">"Answer"</label>
                    <input
                        id="answer"
                        node_ref=input_ref
                        type="text"
                        inputmode=input_mode
                        autocomplete="off"
                        autocapitalize="off"
                        spellcheck="false"
                        enterkeyhint="go"
                        prop:value=move || answer.get()
                        on:input=move |event| on_input(event)
                    />
                    <button class="primary" type="submit">"Submit"</button>
                </form>

                <div class="feedback-slot" aria-live="polite">
                    {move || feedback.get().map(|feedback| {
                        if feedback.correct {
                            view! {
                                <p class="feedback correct">
                                    <span aria-hidden="true">"✓ "</span>"Correct"
                                </p>
                            }.into_any()
                        } else {
                            view! {
                                <p class="feedback incorrect">
                                    <span aria-hidden="true">"✕ "</span>
                                    "Incorrect — answer: " {feedback.expected.to_string()}
                                </p>
                            }.into_any()
                        }
                    })}
                </div>

                <p class="progress" aria-live="polite">
                    {move || {
                        let state = state.get();
                        format!("{} / {}", state.correct, state.attempted)
                    }}
                </p>
            </section>

            <section class="results-panel panel" class:hidden=move || state.get().status != GameStatus::Finished>
                <p class="eyebrow">"Time"</p>
                <h2>"Game over"</h2>
                <p class="result-score">{move || state.get().score.to_string()}</p>
                <p class="result-caption">"correct answers"</p>

                <dl class="result-stats">
                    <div>
                        <dt>"Attempted"</dt>
                        <dd>{move || state.get().attempted.to_string()}</dd>
                    </div>
                    <div>
                        <dt>"Correct"</dt>
                        <dd>{move || state.get().correct.to_string()}</dd>
                    </div>
                    <div>
                        <dt>"Incorrect"</dt>
                        <dd>{move || state.get().incorrect.to_string()}</dd>
                    </div>
                </dl>

                <div class="result-actions">
                    <button class="primary" type="button" on:click=move |_| play_again()>
                        "Play again"
                    </button>
                    <A href="/" attr:class="button secondary">"Change configuration"</A>
                </div>

                <p class="share">
                    <span>"Share this configuration: "</span>
                    <code class="share-url">{share_url}</code>
                </p>
            </section>
        </main>
    }
}

#[component]
fn PromptView(prompt: Prompt) -> AnyView {
    match prompt {
        Prompt::Arithmetic {
            left,
            operator,
            right,
        } => view! {
            <p class="arithmetic-question">
                {left} " " {operator_symbol(operator)} " " {right}
            </p>
        }
        .into_any(),
        Prompt::Bayes {
            population,
            with_condition,
            true_positives,
            without_condition,
            false_positives,
        } => view! {
            <div class="bayes-question">
                <p>
                    "Of " <strong>{population}</strong> " people, "
                    <strong>{with_condition}</strong> " have a condition. "
                    <strong>{true_positives}</strong> " of them test positive. "
                    "Of the " <strong>{without_condition}</strong> " people without "
                    "the condition, " <strong>{false_positives}</strong> " test positive."
                </p>
                <p class="subquestion">
                    "If a person tests positive, what percentage have the condition?"
                </p>
            </div>
        }
        .into_any(),
        Prompt::VectorLength { components } => {
            let components = components
                .iter()
                .map(ToString::to_string)
                .collect::<Vec<_>>()
                .join(", ");

            view! {
                <div class="vector-question">
                    <p class="vector">"v = (" {components} ")"</p>
                    <p class="subquestion">"||v|| = ?"</p>
                </div>
            }
            .into_any()
        }
    }
}

fn operator_symbol(operator: ArithmeticOp) -> &'static str {
    match operator {
        ArithmeticOp::Add => "+",
        ArithmeticOp::Subtract => "−",
        ArithmeticOp::Multiply => "×",
        ArithmeticOp::Divide => "÷",
    }
}

fn format_remaining(remaining: Duration) -> String {
    let seconds = remaining.as_secs() + u64::from(remaining.subsec_nanos() > 0);
    format!("{:02}:{:02}", seconds / 60, seconds % 60)
}

fn stop_interval(interval: RwSignal<Option<IntervalHandle>>) {
    if let Some(handle) = interval.get() {
        handle.clear();
        interval.set(None);
    }
}

fn focus_input(input_ref: &NodeRef<html::Input>) {
    if let Some(input) = input_ref.get() {
        let _ = input.focus();
    }
}

fn schedule_focus(input_ref: NodeRef<html::Input>) {
    set_timeout(move || focus_input(&input_ref), Duration::from_millis(0));
}
