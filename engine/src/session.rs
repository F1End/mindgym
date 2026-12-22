use std::time::Duration;

use rand::SeedableRng;
use rand_chacha::ChaCha8Rng;

use crate::answer::Answer;
use crate::arithmetic::ArithmeticGame;
use crate::bayes::BayesGame;
use crate::core::{AnswerResult, Game, GameState, GameStatus, Question};
use crate::errors::GameError;
use crate::linear_algebra::LinearAlgebraGame;

pub(crate) enum GameKind {
    Arithmetic(ArithmeticGame),
    Bayes(BayesGame),
    LinearAlgebra(LinearAlgebraGame),
}

pub(crate) struct GameSession {
    kind: GameKind,
    rng: ChaCha8Rng,
    duration: Duration,
    status: GameStatus,
    start_at: Option<Duration>,
    elapsed: Duration,
    remaining: Duration,
    score: u32,
    attempted: u32,
    correct: u32,
    incorrect: u32,
    current: Option<Question>,
    expected: Option<Answer>,
    next_id: u64,
}

impl GameSession {
    pub(crate) fn new(kind: GameKind, duration: Duration, seed: u64) -> Self {
        Self {
            kind,
            rng: ChaCha8Rng::seed_from_u64(seed),
            duration,
            status: GameStatus::NotStarted,
            start_at: None,
            elapsed: Duration::ZERO,
            remaining: duration,
            score: 0,
            attempted: 0,
            correct: 0,
            incorrect: 0,
            current: None,
            expected: None,
            next_id: 0,
        }
    }

    fn refresh(&mut self, now: Duration) {
        if self.status != GameStatus::Running {
            return;
        }

        let Some(start_at) = self.start_at else {
            return;
        };

        let elapsed = now.saturating_sub(start_at).min(self.duration);
        self.elapsed = elapsed;
        self.remaining = self.duration.saturating_sub(elapsed);

        if elapsed >= self.duration {
            self.status = GameStatus::Finished;
        }
    }

    fn advance_question(&mut self) {
        self.next_id += 1;
        let id = self.next_id;
        let (question, expected) = match &mut self.kind {
            GameKind::Arithmetic(game) => game.next_question(&mut self.rng, id),
            GameKind::Bayes(game) => game.next_question(&mut self.rng, id),
            GameKind::LinearAlgebra(game) => game.next_question(&mut self.rng, id),
        };
        self.current = Some(question);
        self.expected = Some(expected);
    }
}

impl Game for GameSession {
    fn start(&mut self, now: Duration) {
        if self.status != GameStatus::NotStarted {
            return;
        }

        self.status = GameStatus::Running;
        self.start_at = Some(now);
        self.elapsed = Duration::ZERO;
        self.remaining = self.duration;
        self.advance_question();
    }

    fn tick(&mut self, now: Duration) -> GameState {
        self.refresh(now);
        self.state()
    }

    fn current_question(&self) -> Option<&Question> {
        self.current.as_ref()
    }

    fn submit_answer(&mut self, raw: &str, now: Duration) -> Result<AnswerResult, GameError> {
        if self.status == GameStatus::NotStarted {
            return Err(GameError::GameNotStarted);
        }

        if let Some(start_at) = self.start_at {
            if now.saturating_sub(start_at) >= self.duration {
                self.refresh(now);
                return Err(GameError::SubmittedAfterEndTime);
            }
        }

        if self.status == GameStatus::Finished {
            return Err(GameError::GameAlreadyFinished);
        }

        self.refresh(now);

        let submitted = Answer::parse(raw)?;
        let Some(expected) = self.expected else {
            return Err(GameError::NoCurrentQuestion);
        };

        let correct = submitted.matches(expected);
        self.attempted += 1;
        if correct {
            self.correct += 1;
            self.score += 1;
        } else {
            self.incorrect += 1;
        }

        self.advance_question();

        Ok(AnswerResult {
            correct,
            submitted,
            expected,
            next_question: self.current.clone(),
            state: self.state(),
        })
    }

    fn state(&self) -> GameState {
        GameState {
            status: self.status,
            score: self.score,
            attempted: self.attempted,
            correct: self.correct,
            incorrect: self.incorrect,
            elapsed: self.elapsed,
            remaining: self.remaining,
            duration: self.duration,
        }
    }

    fn is_finished(&self) -> bool {
        self.status == GameStatus::Finished
    }
}
