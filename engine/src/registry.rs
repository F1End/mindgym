use std::fmt;

use rand_chacha::ChaCha8Rng;

use crate::answer::Answer;
use crate::arithmetic;
use crate::bayes;
use crate::config::RowConfig;
use crate::core::Question;
use crate::errors::ConfigError;
use crate::hints::{Hint, HINT_LEN2, HINT_LEN3, HINT_POS};
use crate::linear_algebra;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum GameKind {
    Arithmetic,
    Bayes,
    LinearAlgebra,
}

impl GameKind {
    pub const ALL: [GameKind; 3] = [
        GameKind::Arithmetic,
        GameKind::Bayes,
        GameKind::LinearAlgebra,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            GameKind::Arithmetic => "arithmetic",
            GameKind::Bayes => "bayes",
            GameKind::LinearAlgebra => "linear-algebra",
        }
    }

    pub fn title(self) -> &'static str {
        match self {
            GameKind::Arithmetic => "Arithmetic",
            GameKind::Bayes => "Bayes",
            GameKind::LinearAlgebra => "Linear Algebra",
        }
    }
}

impl std::str::FromStr for GameKind {
    type Err = ConfigError;

    fn from_str(raw: &str) -> Result<Self, Self::Err> {
        match raw {
            "arithmetic" => Ok(GameKind::Arithmetic),
            "bayes" => Ok(GameKind::Bayes),
            "linear-algebra" => Ok(GameKind::LinearAlgebra),
            _ => Err(ConfigError::UnknownGameType(raw.to_string())),
        }
    }
}

impl fmt::Display for GameKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct SubtypeId(&'static str);

impl SubtypeId {
    pub const fn as_str(self) -> &'static str {
        self.0
    }
}

impl fmt::Display for SubtypeId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.0)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VariableSpec {
    pub key: &'static str,
    pub label: &'static str,
    pub bounds: (i64, i64),
    pub default: (i64, i64),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AnswerRangeSpec {
    pub label: &'static str,
    pub bounds: (i64, i64),
    pub default: (i64, i64),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FlagSpec {
    pub key: &'static str,
    pub label: &'static str,
    pub default: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SubtypeSpec {
    pub id: SubtypeId,
    pub game: GameKind,
    pub label: &'static str,
    pub inputs: &'static [VariableSpec],
    pub answer: Option<AnswerRangeSpec>,
    pub flags: &'static [FlagSpec],
    pub hint: Option<&'static Hint>,
}

pub const ADD: SubtypeSpec = SubtypeSpec {
    id: SubtypeId("add"),
    game: GameKind::Arithmetic,
    label: "Addition",
    inputs: &[
        VariableSpec {
            key: "a",
            label: "A",
            bounds: (0, 100_000),
            default: (10, 99),
        },
        VariableSpec {
            key: "b",
            label: "B",
            bounds: (0, 100_000),
            default: (10, 99),
        },
    ],
    answer: None,
    flags: &[],
    hint: None,
};

pub const SUB: SubtypeSpec = SubtypeSpec {
    id: SubtypeId("sub"),
    game: GameKind::Arithmetic,
    label: "Subtraction",
    inputs: &[
        VariableSpec {
            key: "a",
            label: "A",
            bounds: (0, 100_000),
            default: (10, 99),
        },
        VariableSpec {
            key: "b",
            label: "B",
            bounds: (0, 100_000),
            default: (10, 99),
        },
    ],
    answer: None,
    flags: &[FlagSpec {
        key: "neg",
        label: "Allow negative results",
        default: false,
    }],
    hint: None,
};

pub const MUL: SubtypeSpec = SubtypeSpec {
    id: SubtypeId("mul"),
    game: GameKind::Arithmetic,
    label: "Multiplication",
    inputs: &[
        VariableSpec {
            key: "a",
            label: "A",
            bounds: (0, 100_000),
            default: (2, 20),
        },
        VariableSpec {
            key: "b",
            label: "B",
            bounds: (0, 100_000),
            default: (2, 20),
        },
    ],
    answer: None,
    flags: &[],
    hint: None,
};

pub const DIV: SubtypeSpec = SubtypeSpec {
    id: SubtypeId("div"),
    game: GameKind::Arithmetic,
    label: "Division",
    inputs: &[
        VariableSpec {
            key: "divisor",
            label: "Divisor",
            bounds: (1, 10_000),
            default: (2, 12),
        },
        VariableSpec {
            key: "quotient",
            label: "Quotient",
            bounds: (0, 10_000),
            default: (2, 12),
        },
    ],
    answer: None,
    flags: &[],
    hint: None,
};

pub const LEN2: SubtypeSpec = SubtypeSpec {
    id: SubtypeId("len2"),
    game: GameKind::LinearAlgebra,
    label: "Vector length, 2D",
    inputs: &[VariableSpec {
        key: "component",
        label: "Component",
        bounds: (1, 100),
        default: (1, 20),
    }],
    answer: Some(AnswerRangeSpec {
        label: "Length",
        bounds: (1, 200),
        default: (5, 50),
    }),
    flags: &[],
    hint: Some(&HINT_LEN2),
};

pub const LEN3: SubtypeSpec = SubtypeSpec {
    id: SubtypeId("len3"),
    game: GameKind::LinearAlgebra,
    label: "Vector length, 3D",
    inputs: &[VariableSpec {
        key: "component",
        label: "Component",
        bounds: (1, 100),
        default: (1, 20),
    }],
    answer: Some(AnswerRangeSpec {
        label: "Length",
        bounds: (1, 200),
        default: (3, 30),
    }),
    flags: &[],
    hint: Some(&HINT_LEN3),
};

pub const POS: SubtypeSpec = SubtypeSpec {
    id: SubtypeId("pos"),
    game: GameKind::Bayes,
    label: "Posterior after a positive test",
    inputs: &[
        VariableSpec {
            key: "tp",
            label: "True positives",
            bounds: (1, 1000),
            default: (1, 50),
        },
        VariableSpec {
            key: "fp",
            label: "False positives",
            bounds: (1, 1000),
            default: (1, 50),
        },
    ],
    answer: Some(AnswerRangeSpec {
        label: "Percentage",
        bounds: (1, 99),
        default: (10, 90),
    }),
    flags: &[],
    hint: Some(&HINT_POS),
};

pub const ALL_SUBTYPES: &[SubtypeSpec] = &[ADD, SUB, MUL, DIV, LEN2, LEN3, POS];

pub fn subtypes(game: GameKind) -> &'static [SubtypeSpec] {
    match game {
        GameKind::Arithmetic => &ALL_SUBTYPES[0..4],
        GameKind::Bayes => &ALL_SUBTYPES[6..7],
        GameKind::LinearAlgebra => &ALL_SUBTYPES[4..6],
    }
}

pub fn subtype_by_id(id: SubtypeId) -> &'static SubtypeSpec {
    ALL_SUBTYPES
        .iter()
        .find(|spec| spec.id == id)
        .expect("unknown subtype id")
}

pub fn subtype_by_key(game: GameKind, key: &str) -> Option<&'static SubtypeSpec> {
    subtypes(game).iter().find(|spec| spec.id.as_str() == key)
}

pub fn hint_for(subtype: SubtypeId) -> Option<&'static Hint> {
    subtype_by_id(subtype).hint
}

#[derive(Debug, Clone)]
pub(crate) enum Prepared {
    Arithmetic(arithmetic::ArithmeticPrepared),
    Bayes(bayes::BayesPrepared),
    LinearAlgebra(linear_algebra::LinearAlgebraPrepared),
}

#[derive(Debug, Clone)]
pub(crate) struct Generated {
    pub question: Question,
    pub answer: Answer,
}

pub(crate) trait SubtypeImpl: Sync {
    fn spec(&self) -> &'static SubtypeSpec;
    fn prepare(&self, row: &RowConfig) -> Result<Prepared, ConfigError>;
    fn generate(&self, prepared: &Prepared, rng: &mut ChaCha8Rng, id: u64) -> Generated;
}

static IMPLS: &[&dyn SubtypeImpl] = &[
    &arithmetic::ADD_IMPL,
    &arithmetic::SUB_IMPL,
    &arithmetic::MUL_IMPL,
    &arithmetic::DIV_IMPL,
    &linear_algebra::LEN2_IMPL,
    &linear_algebra::LEN3_IMPL,
    &bayes::POS_IMPL,
];

fn impl_for(id: SubtypeId) -> &'static dyn SubtypeImpl {
    IMPLS
        .iter()
        .copied()
        .find(|imp| imp.spec().id == id)
        .expect("unknown subtype id")
}

pub(crate) fn prepare_row(row: &RowConfig) -> Result<Prepared, ConfigError> {
    impl_for(row.subtype).prepare(row)
}

pub(crate) fn generate_row(
    subtype: SubtypeId,
    prepared: &Prepared,
    rng: &mut ChaCha8Rng,
    id: u64,
) -> Generated {
    impl_for(subtype).generate(prepared, rng, id)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn subtype_ids_and_flag_keys_are_unique() {
        let mut ids = std::collections::HashSet::new();
        for spec in ALL_SUBTYPES {
            assert!(ids.insert(spec.id), "duplicate subtype id {}", spec.id);
            let mut flags = std::collections::HashSet::new();
            for flag in spec.flags {
                assert!(flags.insert(flag.key), "duplicate flag {}", flag.key);
            }
        }
    }

    #[test]
    fn defaults_are_within_bounds_and_feasible() {
        use crate::config::{Range, RangeTarget, Tries};
        use std::collections::BTreeSet;
        use std::time::Duration;

        for spec in ALL_SUBTYPES {
            let mut ranges = Vec::new();
            for variable in spec.inputs {
                assert!(variable.default.0 >= variable.bounds.0);
                assert!(variable.default.1 <= variable.bounds.1);
                assert!(variable.default.0 <= variable.default.1);
                ranges.push(Range {
                    min: variable.default.0,
                    max: variable.default.1,
                });
            }
            if let Some(answer) = spec.answer {
                assert!(answer.default.0 >= answer.bounds.0);
                assert!(answer.default.1 <= answer.bounds.1);
                assert!(answer.default.0 <= answer.default.1);
            }
            let config = crate::config::GameConfig {
                game: spec.game,
                duration: Duration::from_secs(60),
                tries: Tries::Limited(1),
                rows: vec![RowConfig {
                    subtype: spec.id,
                    target: RangeTarget::Inputs,
                    ranges,
                    flags: spec
                        .flags
                        .iter()
                        .filter(|flag| flag.default)
                        .map(|flag| flag.key.to_string())
                        .collect::<BTreeSet<_>>(),
                }],
            };
            assert_eq!(config.validate(), Ok(()), "default infeasible: {}", spec.id);
        }
    }

    #[test]
    fn every_non_arithmetic_subtype_has_a_hint() {
        for spec in ALL_SUBTYPES {
            if spec.game != GameKind::Arithmetic {
                let hint = spec.hint.expect("missing hint");
                assert!(!hint.steps.is_empty());
                assert!(!hint.example.problem.is_empty());
                assert!(!hint.example.working.is_empty());
                assert!(!hint.example.answer.is_empty());
            }
        }
    }
}
