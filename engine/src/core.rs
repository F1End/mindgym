use std::time::Duration;

use crate::answer::Answer;
use crate::errors::GameError;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ArithmeticOp {
    Add,
    Subtract,
    Multiply,
    Divide,
}

impl ArithmeticOp {
    pub fn symbol(self) -> &'static str {
        match self {
            ArithmeticOp::Add => "+",
            ArithmeticOp::Subtract => "-",
            ArithmeticOp::Multiply => "x",
            ArithmeticOp::Divide => "/",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            ArithmeticOp::Add => "Addition",
            ArithmeticOp::Subtract => "Subtraction",
            ArithmeticOp::Multiply => "Multiplication",
            ArithmeticOp::Divide => "Division",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Prompt {
    Arithmetic {
        left: i64,
        operator: ArithmeticOp,
        right: i64,
    },
    Bayes {
        population: u32,
        with_condition: u32,
        true_positives: u32,
        without_condition: u32,
        false_positives: u32,
    },
    VectorLength {
        components: Vec<i64>,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Question {
    pub id: u64,
    pub prompt: Prompt,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GameStatus {
    NotStarted,
    Running,
    Finished,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GameState {
    pub status: GameStatus,
    pub score: u32,
    pub attempted: u32,
    pub correct: u32,
    pub incorrect: u32,
    pub elapsed: Duration,
    pub remaining: Duration,
    pub duration: Duration,
}

impl GameState {
    pub fn is_finished(&self) -> bool {
        self.status == GameStatus::Finished
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AnswerResult {
    pub correct: bool,
    pub submitted: Answer,
    pub expected: Answer,
    pub next_question: Option<Question>,
    pub state: GameState,
}

/// The framework-agnostic contract every game is played through.
///
/// `now` is a monotonically increasing duration supplied by the caller. The
/// engine owns the timing *semantics* (start time, end time, rejection of late
/// answers) while the frontend owns the clock and rendering.
pub trait Game {
    fn start(&mut self, now: Duration);
    fn tick(&mut self, now: Duration) -> GameState;
    fn current_question(&self) -> Option<&Question>;
    fn submit_answer(&mut self, raw: &str, now: Duration) -> Result<AnswerResult, GameError>;
    fn state(&self) -> GameState;
    fn is_finished(&self) -> bool;
}
