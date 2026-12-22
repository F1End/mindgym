use rand::Rng;
use rand_chacha::ChaCha8Rng;

use crate::answer::Answer;
use crate::config::LinearAlgebraConfig;
use crate::core::{Prompt, Question};

const PYTHAGOREAN_2D: &[((i64, i64), i64)] = &[
    ((3, 4), 5),
    ((5, 12), 13),
    ((8, 15), 17),
    ((7, 24), 25),
    ((20, 21), 29),
    ((9, 40), 41),
    ((12, 35), 37),
    ((28, 45), 53),
    ((11, 60), 61),
    ((33, 56), 65),
];

const PYTHAGOREAN_3D: &[((i64, i64, i64), i64)] = &[
    ((1, 2, 2), 3),
    ((2, 3, 6), 7),
    ((1, 4, 8), 9),
    ((3, 4, 12), 13),
    ((2, 6, 9), 11),
    ((4, 4, 7), 9),
    ((2, 10, 11), 15),
    ((6, 6, 7), 11),
    ((1, 12, 12), 17),
    ((4, 13, 16), 21),
];

#[derive(Debug, Clone)]
pub(crate) struct LinearAlgebraGame {
    config: LinearAlgebraConfig,
}

impl LinearAlgebraGame {
    pub(crate) fn new(config: LinearAlgebraConfig) -> Self {
        Self { config }
    }

    pub(crate) fn next_question(&self, rng: &mut ChaCha8Rng, id: u64) -> (Question, Answer) {
        let (components, norm) = match self.config.dimension {
            3 => {
                let (base, norm) = PYTHAGOREAN_3D[rng.random_range(0..PYTHAGOREAN_3D.len())];
                (vec![base.0, base.1, base.2], norm)
            }
            _ => {
                let (base, norm) = PYTHAGOREAN_2D[rng.random_range(0..PYTHAGOREAN_2D.len())];
                (vec![base.0, base.1], norm)
            }
        };

        let scale = i64::from(rng.random_range(1_u32..=9_u32));
        let mut components: Vec<i64> = components
            .into_iter()
            .map(|component| {
                let sign = if rng.random_bool(0.5) { -1 } else { 1 };
                component * scale * sign
            })
            .collect();

        shuffle(rng, &mut components);

        (
            Question {
                id,
                prompt: Prompt::VectorLength { components },
            },
            Answer::Integer(norm * scale),
        )
    }
}

fn shuffle(rng: &mut ChaCha8Rng, values: &mut [i64]) {
    for index in (1..values.len()).rev() {
        let swap_with = rng.random_range(0..=index);
        values.swap(index, swap_with);
    }
}
