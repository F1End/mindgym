use rand::Rng;
use rand_chacha::ChaCha8Rng;

use crate::answer::Answer;
use crate::config::{ArithmeticConfig, OperandRange};
use crate::core::{ArithmeticOp, Prompt, Question};

#[derive(Debug, Clone)]
pub(crate) struct ArithmeticGame {
    config: ArithmeticConfig,
}

impl ArithmeticGame {
    pub(crate) fn new(config: ArithmeticConfig) -> Self {
        Self { config }
    }

    pub(crate) fn next_question(&self, rng: &mut ChaCha8Rng, id: u64) -> (Question, Answer) {
        let mut operations = Vec::with_capacity(2);
        if let Some(range) = self.config.addition {
            operations.push((ArithmeticOp::Add, range));
        }
        if let Some(range) = self.config.multiplication {
            operations.push((ArithmeticOp::Multiply, range));
        }

        // `create_game` validates that at least one MVP operation is enabled.
        let (operator, range) = operations[rng.random_range(0..operations.len())];
        let left = i64::from(random_in_range(rng, range));
        let right = i64::from(random_in_range(rng, range));

        let value = match operator {
            ArithmeticOp::Add => left + right,
            ArithmeticOp::Multiply => left * right,
            ArithmeticOp::Subtract => left - right,
            ArithmeticOp::Divide => left / right.max(1),
        };

        (
            Question {
                id,
                prompt: Prompt::Arithmetic {
                    left,
                    operator,
                    right,
                },
            },
            Answer::Integer(value),
        )
    }
}

fn random_in_range(rng: &mut ChaCha8Rng, range: OperandRange) -> u32 {
    rng.random_range(range.min..=range.max)
}
