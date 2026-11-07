use thiserror::Error;

/// Errors raised while turning raw query parameters into a typed `GameConfig`.
///
/// These are produced by configuration parsing/validation only. A game is
/// never created from an invalid configuration.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum ConfigError {
    #[error("unknown game type: {0}")]
    UnknownGameType(String),

    #[error("invalid range for {field}: {reason}")]
    InvalidRange {
        field: String,
        reason: RangeErrorReason,
    },

    #[error("invalid duration: {0}")]
    InvalidDuration(String),

    #[error("missing required field: {0}")]
    MissingRequiredField(String),

    #[error("no operations enabled")]
    NoOperationsEnabled,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum RangeErrorReason {
    #[error("minimum is greater than maximum")]
    MinGreaterThanMax,

    #[error("value is not a number")]
    NotANumber,

    #[error("value is out of bounds")]
    OutOfBounds,
}

/// Errors raised once a game exists.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum GameError {
    #[error("game is already finished")]
    GameAlreadyFinished,

    #[error("game has not started")]
    GameNotStarted,

    #[error("answer submitted after the end time")]
    SubmittedAfterEndTime,

    #[error("invalid answer format: {0}")]
    InvalidAnswerFormat(String),

    #[error("no current question")]
    NoCurrentQuestion,
}
