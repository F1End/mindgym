use std::fmt;
use std::time::Duration;

use crate::errors::{ConfigError, RangeErrorReason};

pub const DEFAULT_DURATION_SECS: u64 = 60;
pub const MIN_DURATION_SECS: u64 = 5;
pub const MAX_DURATION_SECS: u64 = 600;
pub const MAX_OPERAND: u32 = 9_999;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OperandRange {
    pub min: u32,
    pub max: u32,
}

impl OperandRange {
    pub fn new(min: u32, max: u32) -> Self {
        Self { min, max }
    }

    fn validate(self, field: &str) -> Result<(), ConfigError> {
        if self.min > self.max {
            return Err(ConfigError::InvalidRange {
                field: field.to_string(),
                reason: RangeErrorReason::MinGreaterThanMax,
            });
        }
        if self.max > MAX_OPERAND {
            return Err(ConfigError::InvalidRange {
                field: field.to_string(),
                reason: RangeErrorReason::OutOfBounds,
            });
        }
        Ok(())
    }
}

impl fmt::Display for OperandRange {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}-{}", self.min, self.max)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArithmeticConfig {
    pub addition: Option<OperandRange>,
    pub subtraction: Option<OperandRange>,
    pub multiplication: Option<OperandRange>,
    pub division: Option<OperandRange>,
    pub duration: Duration,
}

impl ArithmeticConfig {
    fn summary(&self) -> String {
        let mut parts = Vec::new();
        if let Some(range) = self.addition {
            parts.push(format!("Addition {range}"));
        }
        if let Some(range) = self.subtraction {
            parts.push(format!("Subtraction {range}"));
        }
        if let Some(range) = self.multiplication {
            parts.push(format!("Multiplication {range}"));
        }
        if let Some(range) = self.division {
            parts.push(format!("Division {range}"));
        }
        parts.join(", ")
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BayesConfig {
    pub duration: Duration,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LinearAlgebraConfig {
    pub dimension: u8,
    pub duration: Duration,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GameConfig {
    Arithmetic(ArithmeticConfig),
    Bayes(BayesConfig),
    LinearAlgebra(LinearAlgebraConfig),
}

impl GameConfig {
    pub fn duration(&self) -> Duration {
        match self {
            GameConfig::Arithmetic(config) => config.duration,
            GameConfig::Bayes(config) => config.duration,
            GameConfig::LinearAlgebra(config) => config.duration,
        }
    }

    pub fn game_type(&self) -> &'static str {
        match self {
            GameConfig::Arithmetic(_) => "arithmetic",
            GameConfig::Bayes(_) => "bayes",
            GameConfig::LinearAlgebra(_) => "linear-algebra",
        }
    }

    pub fn title(&self) -> &'static str {
        match self {
            GameConfig::Arithmetic(_) => "Arithmetic",
            GameConfig::Bayes(_) => "Bayes",
            GameConfig::LinearAlgebra(_) => "Linear Algebra",
        }
    }

    pub fn summary(&self) -> String {
        let seconds = self.duration().as_secs();
        match self {
            GameConfig::Arithmetic(config) => {
                format!("{}, {seconds} seconds", config.summary())
            }
            GameConfig::Bayes(_) => {
                format!("Natural-frequency probability, {seconds} seconds")
            }
            GameConfig::LinearAlgebra(config) => {
                format!(
                    "{}-dimensional vectors, {seconds} seconds",
                    config.dimension
                )
            }
        }
    }

    pub fn validate(&self) -> Result<(), ConfigError> {
        validate_duration(self.duration())?;
        match self {
            GameConfig::Arithmetic(config) => {
                if config.addition.is_none() && config.multiplication.is_none() {
                    return Err(ConfigError::NoOperationsEnabled);
                }
                for (field, range) in [
                    ("add", config.addition),
                    ("sub", config.subtraction),
                    ("mul", config.multiplication),
                    ("div", config.division),
                ] {
                    if let Some(range) = range {
                        range.validate(field)?;
                    }
                }
                Ok(())
            }
            GameConfig::Bayes(_) => Ok(()),
            GameConfig::LinearAlgebra(config) => {
                if !matches!(config.dimension, 2 | 3) {
                    return Err(ConfigError::InvalidRange {
                        field: "dimension".to_string(),
                        reason: RangeErrorReason::OutOfBounds,
                    });
                }
                Ok(())
            }
        }
    }
}

/// Parse a game type and already-URL-decoded query parameters into a typed
/// configuration. The engine intentionally does not know how a URL is encoded.
pub fn parse_config(
    game_type: &str,
    params: &[(String, String)],
) -> Result<GameConfig, ConfigError> {
    let config = match game_type {
        "arithmetic" => {
            let addition = param(params, "add")
                .map(|raw| parse_operand_range("add", raw))
                .transpose()?;
            let multiplication = param(params, "mul")
                .map(|raw| parse_operand_range("mul", raw))
                .transpose()?;

            if addition.is_none() && multiplication.is_none() {
                return Err(ConfigError::NoOperationsEnabled);
            }

            GameConfig::Arithmetic(ArithmeticConfig {
                addition,
                subtraction: None,
                multiplication,
                division: None,
                duration: parse_duration(params)?,
            })
        }
        "bayes" => GameConfig::Bayes(BayesConfig {
            duration: parse_duration(params)?,
        }),
        "linear-algebra" => {
            let dimension = match param(params, "dimension") {
                Some(raw) => {
                    let dimension = raw.parse::<u8>().map_err(|_| ConfigError::InvalidRange {
                        field: "dimension".to_string(),
                        reason: RangeErrorReason::NotANumber,
                    })?;
                    if !matches!(dimension, 2 | 3) {
                        return Err(ConfigError::InvalidRange {
                            field: "dimension".to_string(),
                            reason: RangeErrorReason::OutOfBounds,
                        });
                    }
                    dimension
                }
                None => 2,
            };

            GameConfig::LinearAlgebra(LinearAlgebraConfig {
                dimension,
                duration: parse_duration(params)?,
            })
        }
        other => return Err(ConfigError::UnknownGameType(other.to_string())),
    };

    config.validate()?;
    Ok(config)
}

fn param<'a>(params: &'a [(String, String)], key: &str) -> Option<&'a str> {
    params
        .iter()
        .find(|(name, _)| name == key)
        .map(|(_, value)| value.as_str())
}

fn parse_duration(params: &[(String, String)]) -> Result<Duration, ConfigError> {
    let Some(raw) = param(params, "duration") else {
        return Ok(Duration::from_secs(DEFAULT_DURATION_SECS));
    };

    let seconds = raw.parse::<u64>().map_err(|_| {
        ConfigError::InvalidDuration(format!("{raw:?} is not a whole number of seconds"))
    })?;

    if !(MIN_DURATION_SECS..=MAX_DURATION_SECS).contains(&seconds) {
        return Err(ConfigError::InvalidDuration(format!(
            "{seconds} is outside the allowed range {MIN_DURATION_SECS}-{MAX_DURATION_SECS} seconds"
        )));
    }

    Ok(Duration::from_secs(seconds))
}

fn validate_duration(duration: Duration) -> Result<(), ConfigError> {
    let seconds = duration.as_secs();
    if !(MIN_DURATION_SECS..=MAX_DURATION_SECS).contains(&seconds) {
        return Err(ConfigError::InvalidDuration(format!(
            "{seconds} is outside the allowed range {MIN_DURATION_SECS}-{MAX_DURATION_SECS} seconds"
        )));
    }
    Ok(())
}

fn parse_operand_range(field: &str, raw: &str) -> Result<OperandRange, ConfigError> {
    let Some((min, max)) = raw.split_once('-') else {
        return Err(ConfigError::InvalidRange {
            field: field.to_string(),
            reason: RangeErrorReason::NotANumber,
        });
    };

    let min = min.parse::<u32>().map_err(|_| ConfigError::InvalidRange {
        field: field.to_string(),
        reason: RangeErrorReason::NotANumber,
    })?;
    let max = max.parse::<u32>().map_err(|_| ConfigError::InvalidRange {
        field: field.to_string(),
        reason: RangeErrorReason::NotANumber,
    })?;

    let range = OperandRange::new(min, max);
    range.validate(field)?;
    Ok(range)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::errors::{ConfigError, RangeErrorReason};

    fn params(pairs: &[(&str, &str)]) -> Vec<(String, String)> {
        pairs
            .iter()
            .map(|(key, value)| ((*key).to_string(), (*value).to_string()))
            .collect()
    }

    #[test]
    fn parses_arithmetic_with_default_duration() {
        let config = parse_config(
            "arithmetic",
            &params(&[("add", "99-999"), ("mul", "10-99")]),
        )
        .unwrap();

        let GameConfig::Arithmetic(arithmetic) = config else {
            panic!("wrong variant");
        };
        assert_eq!(arithmetic.addition, Some(OperandRange::new(99, 999)));
        assert_eq!(arithmetic.multiplication, Some(OperandRange::new(10, 99)));
        assert_eq!(arithmetic.duration, Duration::from_secs(60));
    }

    #[test]
    fn parses_arithmetic_with_one_operation() {
        let config = parse_config("arithmetic", &params(&[("add", "1-10")])).unwrap();
        assert_eq!(config.duration(), Duration::from_secs(60));
    }

    #[test]
    fn rejects_arithmetic_with_no_operations() {
        let error = parse_config("arithmetic", &params(&[])).unwrap_err();
        assert_eq!(error, ConfigError::NoOperationsEnabled);
    }

    #[test]
    fn rejects_invalid_ranges() {
        let reversed = parse_config("arithmetic", &params(&[("add", "10-2")])).unwrap_err();
        assert_eq!(
            reversed,
            ConfigError::InvalidRange {
                field: "add".to_string(),
                reason: RangeErrorReason::MinGreaterThanMax,
            }
        );

        let malformed = parse_config("arithmetic", &params(&[("mul", "ten-20")])).unwrap_err();
        assert_eq!(
            malformed,
            ConfigError::InvalidRange {
                field: "mul".to_string(),
                reason: RangeErrorReason::NotANumber,
            }
        );

        let too_large = parse_config("arithmetic", &params(&[("add", "0-10000")])).unwrap_err();
        assert_eq!(
            too_large,
            ConfigError::InvalidRange {
                field: "add".to_string(),
                reason: RangeErrorReason::OutOfBounds,
            }
        );
    }

    #[test]
    fn rejects_invalid_durations() {
        for duration in ["0", "4", "601", "abc", "-5", "1.5"] {
            let error = parse_config("bayes", &params(&[("duration", duration)])).unwrap_err();
            assert!(
                matches!(error, ConfigError::InvalidDuration(_)),
                "expected invalid duration for {duration:?}, got {error:?}"
            );
        }
    }

    #[test]
    fn parses_valid_durations() {
        for duration in ["5", "60", "600"] {
            let config = parse_config("bayes", &params(&[("duration", duration)])).unwrap();
            assert_eq!(
                config.duration(),
                Duration::from_secs(duration.parse().unwrap())
            );
        }
    }

    #[test]
    fn parses_linear_algebra_dimensions() {
        let default = parse_config("linear-algebra", &params(&[])).unwrap();
        let GameConfig::LinearAlgebra(default) = default else {
            panic!("wrong variant");
        };
        assert_eq!(default.dimension, 2);

        let three = parse_config("linear-algebra", &params(&[("dimension", "3")])).unwrap();
        let GameConfig::LinearAlgebra(three) = three else {
            panic!("wrong variant");
        };
        assert_eq!(three.dimension, 3);

        for dimension in ["1", "4", "0", "x"] {
            assert!(
                parse_config("linear-algebra", &params(&[("dimension", dimension)])).is_err(),
                "expected dimension {dimension:?} to fail"
            );
        }
    }

    #[test]
    fn rejects_unknown_game_types() {
        assert_eq!(
            parse_config("geometry", &params(&[])).unwrap_err(),
            ConfigError::UnknownGameType("geometry".to_string())
        );
    }

    #[test]
    fn ignores_unknown_parameters() {
        let config = parse_config(
            "bayes",
            &params(&[("duration", "30"), ("seed", "123"), ("mystery", "yes")]),
        )
        .unwrap();
        assert_eq!(config.duration(), Duration::from_secs(30));
    }

    #[test]
    fn validate_rejects_manually_built_invalid_configs() {
        let config = GameConfig::Arithmetic(ArithmeticConfig {
            addition: None,
            subtraction: None,
            multiplication: None,
            division: None,
            duration: Duration::from_secs(60),
        });
        assert_eq!(config.validate(), Err(ConfigError::NoOperationsEnabled));

        let config = GameConfig::LinearAlgebra(LinearAlgebraConfig {
            dimension: 5,
            duration: Duration::from_secs(60),
        });
        assert_eq!(
            config.validate(),
            Err(ConfigError::InvalidRange {
                field: "dimension".to_string(),
                reason: RangeErrorReason::OutOfBounds,
            })
        );
    }
}
