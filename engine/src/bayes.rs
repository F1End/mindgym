use rand::Rng;
use rand_chacha::ChaCha8Rng;

use crate::answer::Answer;
use crate::config::{Range, RangeTarget, RowConfig};
use crate::core::{Prompt, Question};
use crate::errors::ConfigError;
use crate::registry::{subtype_by_id, Generated, Prepared, SubtypeImpl, SubtypeSpec, POS};

#[derive(Debug, Clone, Copy)]
pub(crate) struct BayesImpl {
    pub(crate) spec: &'static SubtypeSpec,
}

pub(crate) static POS_IMPL: BayesImpl = BayesImpl { spec: &POS };

#[derive(Debug, Clone, Copy)]
pub(crate) struct BayesCandidate {
    pub tp: i64,
    pub fp: i64,
    pub percentage: i64,
}

#[derive(Debug, Clone)]
pub(crate) struct BayesPrepared {
    pub candidates: Vec<BayesCandidate>,
}

impl SubtypeImpl for BayesImpl {
    fn spec(&self) -> &'static SubtypeSpec {
        self.spec
    }

    fn prepare(&self, row: &RowConfig) -> Result<Prepared, ConfigError> {
        let subtype = self.spec.id.as_str().to_string();
        let mut candidates = Vec::new();

        match row.target {
            RangeTarget::Inputs => {
                let [tp_range, fp_range] = expand_ranges(&row.ranges);
                for tp in tp_range.min..=tp_range.max {
                    for fp in fp_range.min..=fp_range.max {
                        let total = tp + fp;
                        let numerator = 100 * tp;
                        if numerator % total == 0 {
                            candidates.push(BayesCandidate {
                                tp,
                                fp,
                                percentage: numerator / total,
                            });
                        }
                    }
                }
            }
            RangeTarget::Answer => {
                let answer = subtype_by_id(self.spec.id)
                    .answer
                    .expect("pos declares an answer range");
                if row.ranges.len() != 1 {
                    return Err(ConfigError::InvalidRange {
                        field: subtype.clone(),
                        reason: crate::errors::RangeErrorReason::WrongRangeCount {
                            expected: 1,
                            found: row.ranges.len(),
                        },
                    });
                }
                for percentage in row.ranges[0].min..=row.ranges[0].max {
                    let divisor = gcd(percentage, 100);
                    let step_tp = percentage / divisor;
                    let step_total = 100 / divisor;
                    let mut k = 1_i64;
                    while k * step_total <= 200 {
                        let tp = k * step_tp;
                        let total = k * step_total;
                        let fp = total - tp;
                        if tp >= answer.bounds.0 && fp >= 1 {
                            candidates.push(BayesCandidate { tp, fp, percentage });
                        }
                        k += 1;
                    }
                }
            }
        }

        if candidates.is_empty() {
            return Err(ConfigError::NoValidQuestions { subtype });
        }

        Ok(Prepared::Bayes(BayesPrepared { candidates }))
    }

    fn generate(&self, prepared: &Prepared, rng: &mut ChaCha8Rng, id: u64) -> Generated {
        let Prepared::Bayes(prepared) = prepared else {
            unreachable!()
        };
        let candidate = prepared.candidates[rng.random_range(0..prepared.candidates.len())];
        let extra = 10_000 - (candidate.tp + candidate.fp);
        let fn_max = ((extra - 1) / 2).max(1);
        let false_negatives = rng.random_range(1..=fn_max);
        let true_negatives = rng.random_range(1..=(extra - false_negatives));

        let with_condition = candidate.tp + false_negatives;
        let without_condition = candidate.fp + true_negatives;

        Generated {
            question: Question {
                id,
                subtype: self.spec.id,
                answer_may_be_negative: false,
                prompt: Prompt::Bayes {
                    population: (with_condition + without_condition) as u32,
                    with_condition: with_condition as u32,
                    true_positives: candidate.tp as u32,
                    without_condition: without_condition as u32,
                    false_positives: candidate.fp as u32,
                },
            },
            answer: Answer::Integer(candidate.percentage),
        }
    }
}

fn expand_ranges(ranges: &[Range]) -> [Range; 2] {
    if ranges.len() == 1 {
        [ranges[0], ranges[0]]
    } else {
        [ranges[0], ranges[1]]
    }
}

fn gcd(mut a: i64, mut b: i64) -> i64 {
    while b != 0 {
        let remainder = a % b;
        a = b;
        b = remainder;
    }
    a
}
