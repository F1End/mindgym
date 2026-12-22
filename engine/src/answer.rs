use std::fmt;

use crate::errors::GameError;

/// A parsed answer submitted at the engine boundary.
///
/// MVP games only produce integer answers, but the engine keeps decimals as a
/// first-class variant so future games can require them without changing the
/// `Game` interface. Comparisons are exact; `f64` is never used.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Answer {
    Integer(i64),
    Decimal(Decimal),
}

/// A fixed-point decimal: `units / 10^scale`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Decimal {
    pub units: i64,
    pub scale: u32,
}

impl Decimal {
    pub const MAX_SCALE: u32 = 18;

    pub fn new(units: i64, scale: u32) -> Self {
        Self { units, scale }
    }

    pub fn as_ratio(self) -> (i128, i128) {
        (i128::from(self.units), 10_i128.pow(self.scale))
    }
}

impl Answer {
    /// Parse the plain, locale-independent numeric text described in the
    /// design: optional leading `-`, digits, and at most one `.` decimal
    /// separator. Commas, exponents, whitespace, and other characters are
    /// rejected.
    pub fn parse(raw: &str) -> Result<Self, GameError> {
        let invalid = || GameError::InvalidAnswerFormat(raw.to_string());

        if raw.is_empty() {
            return Err(invalid());
        }

        let (negative, rest) = match raw.strip_prefix('-') {
            Some(rest) => (true, rest),
            None => (false, raw),
        };

        let mut integer_digits = String::new();
        let mut fraction_digits = String::new();
        let mut saw_dot = false;

        for ch in rest.chars() {
            match ch {
                '0'..='9' => {
                    if saw_dot {
                        fraction_digits.push(ch);
                    } else {
                        integer_digits.push(ch);
                    }
                }
                '.' => {
                    if saw_dot {
                        return Err(invalid());
                    }
                    saw_dot = true;
                }
                _ => return Err(invalid()),
            }
        }

        if integer_digits.is_empty() && fraction_digits.is_empty() {
            return Err(invalid());
        }

        if fraction_digits.len() > Decimal::MAX_SCALE as usize {
            return Err(invalid());
        }

        let combined = format!("{integer_digits}{fraction_digits}");
        let unsigned_units = combined.parse::<i64>().map_err(|_| invalid())?;
        let units = if negative {
            unsigned_units.checked_neg().ok_or_else(invalid)?
        } else {
            unsigned_units
        };

        let scale = fraction_digits.len() as u32;
        if scale == 0 {
            Ok(Answer::Integer(units))
        } else {
            Ok(Answer::Decimal(Decimal::new(units, scale)))
        }
    }

    pub fn as_ratio(self) -> (i128, i128) {
        match self {
            Answer::Integer(value) => (i128::from(value), 1),
            Answer::Decimal(decimal) => decimal.as_ratio(),
        }
    }

    /// Exact mathematical equality, so `5`, `5.0`, and `005.000` all match.
    pub fn matches(self, expected: Answer) -> bool {
        let (left_num, left_den) = self.as_ratio();
        let (right_num, right_den) = expected.as_ratio();
        left_num * right_den == right_num * left_den
    }
}

impl fmt::Display for Answer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Answer::Integer(value) => write!(f, "{value}"),
            Answer::Decimal(decimal) => {
                let negative = decimal.units < 0;
                let mut digits = decimal.units.unsigned_abs().to_string();
                if decimal.scale > 0 {
                    let scale = decimal.scale as usize;
                    if digits.len() <= scale {
                        digits = format!("{}{}", "0".repeat(scale - digits.len() + 1), digits);
                    }
                    let split = digits.len() - scale;
                    digits.insert(split, '.');
                }
                if negative {
                    write!(f, "-{digits}")
                } else {
                    write!(f, "{digits}")
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_integers_and_leading_zeros() {
        assert_eq!(Answer::parse("0").unwrap(), Answer::Integer(0));
        assert_eq!(Answer::parse("007").unwrap(), Answer::Integer(7));
        assert_eq!(Answer::parse("-42").unwrap(), Answer::Integer(-42));
    }

    #[test]
    fn parses_decimals() {
        assert_eq!(
            Answer::parse("5.0").unwrap(),
            Answer::Decimal(Decimal::new(50, 1))
        );
        assert_eq!(
            Answer::parse(".5").unwrap(),
            Answer::Decimal(Decimal::new(5, 1))
        );
        assert_eq!(
            Answer::parse("-0.25").unwrap(),
            Answer::Decimal(Decimal::new(-25, 2))
        );
        assert_eq!(Answer::parse("5.").unwrap(), Answer::Integer(5));
    }

    #[test]
    fn rejects_incomplete_or_malformed_input() {
        for raw in [
            "", "-", ".", "+5", "1,000", "1e5", " 5", "5 ", "5..0", "--5",
        ] {
            assert!(Answer::parse(raw).is_err(), "expected {raw:?} to fail");
        }
    }

    #[test]
    fn compares_exactly_across_equivalent_forms() {
        let expected = Answer::Integer(5);
        assert!(Answer::parse("5").unwrap().matches(expected));
        assert!(Answer::parse("5.0").unwrap().matches(expected));
        assert!(Answer::parse("005.000").unwrap().matches(expected));
        assert!(!Answer::parse("5.0001").unwrap().matches(expected));
    }

    #[test]
    fn displays_decimals() {
        assert_eq!(Answer::parse("5.0").unwrap().to_string(), "5.0");
        assert_eq!(Answer::parse(".05").unwrap().to_string(), "0.05");
        assert_eq!(Answer::parse("-12.5").unwrap().to_string(), "-12.5");
    }
}
