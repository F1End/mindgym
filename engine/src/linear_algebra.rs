use rand::Rng;
use rand_chacha::ChaCha8Rng;

use crate::answer::Answer;
use crate::config::{RangeTarget, RowConfig};
use crate::core::{Prompt, Question};
use crate::errors::{ConfigError, RangeErrorReason};
use crate::registry::{Generated, Prepared, SubtypeImpl, SubtypeSpec, LEN2, LEN3};

#[derive(Debug, Clone, Copy)]
pub(crate) struct LinearAlgebraImpl {
    pub(crate) spec: &'static SubtypeSpec,
}

pub(crate) static LEN2_IMPL: LinearAlgebraImpl = LinearAlgebraImpl { spec: &LEN2 };
pub(crate) static LEN3_IMPL: LinearAlgebraImpl = LinearAlgebraImpl { spec: &LEN3 };

#[derive(Debug, Clone)]
pub(crate) struct LinearAlgebraPrepared {
    pub candidates: Vec<(Vec<i64>, i64)>,
}

impl SubtypeImpl for LinearAlgebraImpl {
    fn spec(&self) -> &'static SubtypeSpec {
        self.spec
    }

    fn prepare(&self, row: &RowConfig) -> Result<Prepared, ConfigError> {
        let subtype = self.spec.id.as_str().to_string();
        if row.ranges.len() != 1 {
            return Err(ConfigError::InvalidRange {
                field: subtype,
                reason: RangeErrorReason::WrongRangeCount {
                    expected: 1,
                    found: row.ranges.len(),
                },
            });
        }

        let range = row.ranges[0];
        let dim = if self.spec.id == LEN2.id { 2 } else { 3 };
        let mut candidates = Vec::new();

        let mut accept = |tuple: Vec<i64>, norm: i64| {
            let valid = match row.target {
                RangeTarget::Inputs => tuple
                    .iter()
                    .all(|component| (range.min..=range.max).contains(component)),
                RangeTarget::Answer => (range.min..=range.max).contains(&norm),
            };
            if valid {
                candidates.push((tuple, norm));
            }
        };

        if dim == 2 {
            for a in 1..=range.max {
                for b in a..=range.max {
                    if let Some(norm) = integer_sqrt(a * a + b * b) {
                        accept(vec![a, b], norm);
                    }
                }
            }
        } else {
            for a in 1..=range.max {
                let a_sq = a * a;
                for b in a..=range.max {
                    let ab_sq = a_sq + b * b;
                    for c in b..=range.max {
                        if let Some(norm) = integer_sqrt(ab_sq + c * c) {
                            accept(vec![a, b, c], norm);
                        }
                    }
                }
            }
        }

        if candidates.is_empty() {
            return Err(ConfigError::NoValidQuestions { subtype });
        }

        Ok(Prepared::LinearAlgebra(LinearAlgebraPrepared {
            candidates,
        }))
    }

    fn generate(&self, prepared: &Prepared, rng: &mut ChaCha8Rng, id: u64) -> Generated {
        let Prepared::LinearAlgebra(prepared) = prepared else {
            unreachable!()
        };
        let (base, norm) = &prepared.candidates[rng.random_range(0..prepared.candidates.len())];
        let mut components: Vec<i64> = base
            .iter()
            .map(|component| {
                let sign = if rng.random_bool(0.5) { -1 } else { 1 };
                component * sign
            })
            .collect();
        shuffle(rng, &mut components);

        Generated {
            question: Question {
                id,
                subtype: self.spec.id,
                answer_may_be_negative: false,
                prompt: Prompt::VectorLength { components },
            },
            answer: Answer::Integer(*norm),
        }
    }
}

fn integer_sqrt(value: i64) -> Option<i64> {
    let root = value.isqrt();
    (root * root == value).then_some(root)
}

fn shuffle(rng: &mut ChaCha8Rng, values: &mut [i64]) {
    for index in (1..values.len()).rev() {
        let swap_with = rng.random_range(0..=index);
        values.swap(index, swap_with);
    }
}
