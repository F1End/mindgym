use rand::Rng;
use rand_chacha::ChaCha8Rng;

use crate::answer::Answer;
use crate::core::{Prompt, Question};

/// Natural-frequency Bayes exercise.
///
/// A target whole-percentage posterior `p` is chosen first, then the positive
/// test counts are constructed as `p * scale` true positives and
/// `(100 - p) * scale` false positives. This makes the correct answer exactly
/// `p` percent, with no rounding or floating-point tolerance.
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct BayesGame;

impl BayesGame {
    pub(crate) fn next_question(&self, rng: &mut ChaCha8Rng, id: u64) -> (Question, Answer) {
        let posterior = rng.random_range(5_u32..=95_u32);
        let scale = rng.random_range(1_u32..=10_u32);

        let true_positives = posterior * scale;
        let false_positives = (100 - posterior) * scale;

        let sick_and_negative = rng.random_range(0_u32..=(true_positives * 4));
        let with_condition = true_positives + sick_and_negative;

        let healthy_and_negative = rng.random_range(0_u32..=(false_positives * 10 + 50));
        let without_condition = false_positives + healthy_and_negative;

        let population = with_condition + without_condition;

        (
            Question {
                id,
                prompt: Prompt::Bayes {
                    population,
                    with_condition,
                    true_positives,
                    without_condition,
                    false_positives,
                },
            },
            Answer::Integer(i64::from(posterior)),
        )
    }
}
