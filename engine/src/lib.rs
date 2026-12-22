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
mod linear_algebra;
mod session;

pub use answer::{Answer, Decimal};
pub use config::{
    parse_config, ArithmeticConfig, BayesConfig, GameConfig, LinearAlgebraConfig, OperandRange,
    DEFAULT_DURATION_SECS, MAX_DURATION_SECS, MAX_OPERAND, MIN_DURATION_SECS,
};
pub use core::{AnswerResult, ArithmeticOp, Game, GameState, GameStatus, Prompt, Question};
pub use errors::{ConfigError, GameError, RangeErrorReason};

use session::{GameKind, GameSession};

/// Create a validated game from a configuration and an externally supplied
/// seed. The engine never generates its own seed.
pub fn create_game(config: GameConfig, seed: u64) -> Result<Box<dyn Game>, ConfigError> {
    config.validate()?;
    let duration = config.duration();

    let kind = match config {
        GameConfig::Arithmetic(arithmetic) => {
            GameKind::Arithmetic(arithmetic::ArithmeticGame::new(arithmetic))
        }
        GameConfig::Bayes(_) => GameKind::Bayes(bayes::BayesGame),
        GameConfig::LinearAlgebra(linear_algebra) => {
            GameKind::LinearAlgebra(linear_algebra::LinearAlgebraGame::new(linear_algebra))
        }
    };

    Ok(Box::new(GameSession::new(kind, duration, seed)))
}
