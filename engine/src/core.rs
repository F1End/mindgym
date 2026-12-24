use std::time::Duration;

use crate::answer::Answer;
use crate::errors::GameError;
use crate::registry::SubtypeId;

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
    pub subtype: SubtypeId,
    pub answer_may_be_negative: bool,
    pub prompt: Prompt,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GameStatus {
    NotStarted,
    Running,
    Finished,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TriesLeft {
    Limited(u32),
    Unlimited,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GameState {
    pub status: GameStatus,
    pub score: u32,
    pub tries_left: TriesLeft,
    pub questions_attempted: u32,
    pub questions_correct: u32,
    pub questions_incorrect: u32,
    pub questions_skipped: u32,
    pub first_try_correct: u32,
    pub total_guesses: u32,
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
pub enum AnswerResult {
    Correct { first_try: bool },
    Incorrect { tries_left: TriesLeft },
    Exhausted { correct_answer: Answer },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SkipResult {
    pub correct_answer: Answer,
}

pub trait Game: Send {
    fn start(&mut self, now: Duration);
    fn tick(&mut self, now: Duration) -> GameState;
    fn current_question(&self) -> Option<&Question>;
    fn submit_answer(&mut self, raw: &str, now: Duration) -> Result<AnswerResult, GameError>;
    fn skip(&mut self, now: Duration) -> Result<SkipResult, GameError>;
    fn state(&self) -> GameState;
    fn is_finished(&self) -> bool;
}
