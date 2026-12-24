use std::time::Duration;

use rand::Rng;

use crate::answer::Answer;
use crate::config::{GameConfig, Tries};
use crate::core::{AnswerResult, Game, GameState, GameStatus, Question, SkipResult, TriesLeft};
use crate::errors::GameError;
use crate::registry::{self, Prepared};
use crate::rng::question_rng;

pub(crate) struct GameSession {
    config: GameConfig,
    prepared: Vec<Prepared>,
    seed: u64,
    status: GameStatus,
    start_at: Option<Duration>,
    elapsed: Duration,
    remaining: Duration,
    score: u32,
    questions_attempted: u32,
    questions_correct: u32,
    questions_incorrect: u32,
    questions_skipped: u32,
    first_try_correct: u32,
    total_guesses: u32,
    current: Question,
    expected: Answer,
    tries_left: TriesLeft,
    had_wrong_guess: bool,
    index: u64,
}

impl GameSession {
    pub(crate) fn new(config: GameConfig, prepared: Vec<Prepared>, seed: u64) -> Self {
        let duration = config.duration;
        let (current, expected) = generate(&config, &prepared, seed, 0);
        Self {
            tries_left: initial_tries(config.tries),
            config,
            prepared,
            seed,
            status: GameStatus::NotStarted,
            start_at: None,
            elapsed: Duration::ZERO,
            remaining: duration,
            score: 0,
            questions_attempted: 0,
            questions_correct: 0,
            questions_incorrect: 0,
            questions_skipped: 0,
            first_try_correct: 0,
            total_guesses: 0,
            current,
            expected,
            had_wrong_guess: false,
            index: 0,
        }
    }

    fn refresh(&mut self, now: Duration) {
        if self.status != GameStatus::Running {
            return;
        }
        let Some(start_at) = self.start_at else {
            return;
        };
        let elapsed = now.saturating_sub(start_at).min(self.config.duration);
        self.elapsed = elapsed;
        self.remaining = self.config.duration.saturating_sub(elapsed);
        if elapsed >= self.config.duration {
            self.status = GameStatus::Finished;
        }
    }

    fn check_active(&mut self, now: Duration) -> Result<(), GameError> {
        if self.status == GameStatus::NotStarted {
            return Err(GameError::GameNotStarted);
        }
        if let Some(start_at) = self.start_at {
            if now.saturating_sub(start_at) >= self.config.duration {
                self.refresh(now);
                return Err(GameError::SubmittedAfterEndTime);
            }
        }
        self.refresh(now);
        if self.status == GameStatus::Finished {
            return Err(GameError::GameAlreadyFinished);
        }
        Ok(())
    }

    fn advance(&mut self) {
        self.index += 1;
        let (current, expected) = generate(&self.config, &self.prepared, self.seed, self.index);
        self.current = current;
        self.expected = expected;
        self.tries_left = initial_tries(self.config.tries);
        self.had_wrong_guess = false;
    }

    fn resolve(&mut self) {
        self.questions_attempted += 1;
        self.advance();
    }
}

fn generate(
    config: &GameConfig,
    prepared: &[Prepared],
    seed: u64,
    index: u64,
) -> (Question, Answer) {
    let mut rng = question_rng(seed, index);
    let row_index = rng.random_range(0..prepared.len());
    let generated = registry::generate_row(
        config.rows[row_index].subtype,
        &prepared[row_index],
        &mut rng,
        index,
    );
    (generated.question, generated.answer)
}

fn initial_tries(tries: Tries) -> TriesLeft {
    match tries {
        Tries::Limited(count) => TriesLeft::Limited(count),
        Tries::Unlimited => TriesLeft::Unlimited,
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
        self.remaining = self.config.duration;
    }

    fn tick(&mut self, now: Duration) -> GameState {
        self.refresh(now);
        self.state()
    }

    fn current_question(&self) -> Option<&Question> {
        Some(&self.current)
    }

    fn submit_answer(&mut self, raw: &str, now: Duration) -> Result<AnswerResult, GameError> {
        self.check_active(now)?;
        let submitted = Answer::parse(raw)?;
        self.total_guesses += 1;

        if submitted.matches(self.expected) {
            let first_try = !self.had_wrong_guess;
            self.score += 1;
            self.questions_correct += 1;
            if first_try {
                self.first_try_correct += 1;
            }
            self.resolve();
            return Ok(AnswerResult::Correct { first_try });
        }

        self.had_wrong_guess = true;
        match self.tries_left {
            TriesLeft::Unlimited => Ok(AnswerResult::Incorrect {
                tries_left: TriesLeft::Unlimited,
            }),
            TriesLeft::Limited(remaining) if remaining > 1 => {
                self.tries_left = TriesLeft::Limited(remaining - 1);
                Ok(AnswerResult::Incorrect {
                    tries_left: self.tries_left,
                })
            }
            TriesLeft::Limited(_) => {
                let correct_answer = self.expected;
                self.questions_incorrect += 1;
                self.resolve();
                Ok(AnswerResult::Exhausted { correct_answer })
            }
        }
    }

    fn skip(&mut self, now: Duration) -> Result<SkipResult, GameError> {
        self.check_active(now)?;
        let correct_answer = self.expected;
        self.questions_incorrect += 1;
        self.questions_skipped += 1;
        self.resolve();
        Ok(SkipResult { correct_answer })
    }

    fn state(&self) -> GameState {
        GameState {
            status: self.status,
            score: self.score,
            tries_left: self.tries_left,
            questions_attempted: self.questions_attempted,
            questions_correct: self.questions_correct,
            questions_incorrect: self.questions_incorrect,
            questions_skipped: self.questions_skipped,
            first_try_correct: self.first_try_correct,
            total_guesses: self.total_guesses,
            elapsed: self.elapsed,
            remaining: self.remaining,
            duration: self.config.duration,
        }
    }

    fn is_finished(&self) -> bool {
        self.status == GameStatus::Finished
    }
}
