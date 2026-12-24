use thiserror::Error;

/// Errors raised while turning raw query parameters into a typed `GameConfig`.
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

    #[error("invalid tries: {0}")]
    InvalidTries(String),

    #[error("invalid seed: {0}")]
    InvalidSeed(String),

    #[error("duplicate parameter: {0}")]
    DuplicateParameter(String),

    #[error("invalid target for {subtype}: {value}")]
    InvalidTarget { subtype: String, value: String },

    #[error("{subtype} does not support an answer range")]
    UnsupportedRangeTarget { subtype: String },

    #[error("invalid flag: {key}")]
    InvalidFlag { key: String },

    #[error("missing required field: {0}")]
    MissingRequiredField(String),

    #[error("no subtypes enabled")]
    NoSubtypesEnabled,

    #[error("no valid questions for {subtype}")]
    NoValidQuestions { subtype: String },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum RangeErrorReason {
    #[error("minimum is greater than maximum")]
    MinGreaterThanMax,

    #[error("value is not a number")]
    NotANumber,

    #[error("value is out of bounds")]
    OutOfBounds,

    #[error("expected {expected} range(s), found {found}")]
    WrongRangeCount { expected: usize, found: usize },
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
