use rand::Rng;
use rand_chacha::ChaCha8Rng;

use crate::answer::Answer;
use crate::config::{Range, RangeTarget, RowConfig};
use crate::core::{ArithmeticOp, Prompt, Question};
use crate::errors::ConfigError;
use crate::registry::{Generated, Prepared, SubtypeImpl, SubtypeSpec, ADD, DIV, MUL, SUB};

#[derive(Debug, Clone, Copy)]
pub(crate) struct ArithmeticImpl {
    pub(crate) spec: &'static SubtypeSpec,
}

pub(crate) static ADD_IMPL: ArithmeticImpl = ArithmeticImpl { spec: &ADD };
pub(crate) static SUB_IMPL: ArithmeticImpl = ArithmeticImpl { spec: &SUB };
pub(crate) static MUL_IMPL: ArithmeticImpl = ArithmeticImpl { spec: &MUL };
pub(crate) static DIV_IMPL: ArithmeticImpl = ArithmeticImpl { spec: &DIV };

#[derive(Debug, Clone)]
pub(crate) struct ArithmeticPrepared {
    pub ranges: [Range; 2],
    pub operator: ArithmeticOp,
    pub answer_may_be_negative: bool,
}

impl SubtypeImpl for ArithmeticImpl {
    fn spec(&self) -> &'static SubtypeSpec {
        self.spec
    }

    fn prepare(&self, row: &RowConfig) -> Result<Prepared, ConfigError> {
        let subtype = self.spec.id.as_str().to_string();
        if row.target != RangeTarget::Inputs {
            return Err(ConfigError::UnsupportedRangeTarget { subtype });
        }
        let ranges = if row.ranges.len() == 1 {
            [row.ranges[0], row.ranges[0]]
        } else {
            [row.ranges[0], row.ranges[1]]
        };

        let operator = match self.spec.id.as_str() {
            "add" => ArithmeticOp::Add,
            "sub" => ArithmeticOp::Subtract,
            "mul" => ArithmeticOp::Multiply,
            "div" => ArithmeticOp::Divide,
            _ => unreachable!(),
        };

        let answer_may_be_negative = self.spec.id == SUB.id && row.flags.contains("neg");

        if self.spec.id == SUB.id && !answer_may_be_negative && ranges[0].max < ranges[1].min {
            return Err(ConfigError::NoValidQuestions { subtype });
        }

        Ok(Prepared::Arithmetic(ArithmeticPrepared {
            ranges,
            operator,
            answer_may_be_negative,
        }))
    }

    fn generate(&self, prepared: &Prepared, rng: &mut ChaCha8Rng, id: u64) -> Generated {
        let Prepared::Arithmetic(prepared) = prepared else {
            unreachable!()
        };
        let [first, second] = prepared.ranges;

        let (left, right, value) = match prepared.operator {
            ArithmeticOp::Add => {
                let left = draw(rng, first);
                let right = draw(rng, second);
                (left, right, left + right)
            }
            ArithmeticOp::Subtract => {
                let (left, right) = if prepared.answer_may_be_negative {
                    (draw(rng, first), draw(rng, second))
                } else {
                    let left = rng.random_range(first.min.max(second.min)..=first.max);
                    let right = rng.random_range(second.min..=second.max.min(left));
                    (left, right)
                };
                (left, right, left - right)
            }
            ArithmeticOp::Multiply => {
                let left = draw(rng, first);
                let right = draw(rng, second);
                (left, right, left * right)
            }
            ArithmeticOp::Divide => {
                let divisor = draw(rng, first);
                let quotient = draw(rng, second);
                (divisor * quotient, divisor, quotient)
            }
        };

        Generated {
            question: Question {
                id,
                subtype: self.spec.id,
                answer_may_be_negative: prepared.answer_may_be_negative,
                prompt: Prompt::Arithmetic {
                    left,
                    operator: prepared.operator,
                    right,
                },
            },
            answer: Answer::Integer(value),
        }
    }
}

fn draw(rng: &mut ChaCha8Rng, range: Range) -> i64 {
    rng.random_range(range.min..=range.max)
}
