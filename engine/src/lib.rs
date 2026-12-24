//! Framework-agnostic game engine for mindgym.
//!
//! This crate deliberately has no dependency on Leptos, Axum, wasm-bindgen,
//! HTML, or browser APIs. It compiles natively for tests and to `wasm32` for
//! the frontend without any code changes.

pub mod answer;
mod arithmetic;
mod bayes;
pub mod config;
pub mod core;
pub mod errors;
pub mod hints;
mod linear_algebra;
pub mod registry;
pub mod rng;
mod session;

pub use answer::{Answer, Decimal};
pub use config::{
    parse_config, GameConfig, Range, RangeTarget, RowConfig, Tries, DEFAULT_DURATION_SECS,
    MAX_DURATION_SECS, MAX_TRIES, MIN_DURATION_SECS,
};
pub use core::{
    AnswerResult, ArithmeticOp, Game, GameState, GameStatus, Prompt, Question, SkipResult,
    TriesLeft,
};
pub use errors::{ConfigError, GameError, RangeErrorReason};
pub use hints::{Hint, HintExample};
pub use registry::{
    hint_for, subtypes, AnswerRangeSpec, FlagSpec, GameKind, SubtypeId, SubtypeSpec, VariableSpec,
};

use session::GameSession;

pub fn create_game(config: GameConfig, seed: u64) -> Result<Box<dyn Game>, ConfigError> {
    config.validate()?;
    let mut prepared = Vec::with_capacity(config.rows.len());
    for row in &config.rows {
        prepared.push(registry::prepare_row(row)?);
    }
    Ok(Box::new(GameSession::new(config, prepared, seed)))
}
