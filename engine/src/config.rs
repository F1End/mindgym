use std::collections::{BTreeSet, HashSet};
use std::fmt;
use std::time::Duration;

use crate::errors::{ConfigError, RangeErrorReason};
use crate::registry::{self, GameKind, SubtypeId, SubtypeSpec};

pub const DEFAULT_DURATION_SECS: u64 = 60;
pub const MIN_DURATION_SECS: u64 = 5;
pub const MAX_DURATION_SECS: u64 = 600;
pub const MAX_TRIES: u32 = 100;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tries {
    Limited(u32),
    Unlimited,
}

impl fmt::Display for Tries {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Tries::Limited(count) => write!(f, "{count}"),
            Tries::Unlimited => f.write_str("0"),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Range {
    pub min: i64,
    pub max: i64,
}

impl fmt::Display for Range {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}-{}", self.min, self.max)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RangeTarget {
    Inputs,
    Answer,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RowConfig {
    pub subtype: SubtypeId,
    pub target: RangeTarget,
    pub ranges: Vec<Range>,
    pub flags: BTreeSet<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GameConfig {
    pub game: GameKind,
    pub duration: Duration,
    pub tries: Tries,
    pub rows: Vec<RowConfig>,
}

impl GameConfig {
    pub fn validate(&self) -> Result<(), ConfigError> {
        validate_duration(self.duration)?;
        if let Tries::Limited(count) = self.tries {
            if count == 0 || count > MAX_TRIES {
                return Err(ConfigError::InvalidTries(count.to_string()));
            }
        }
        if self.rows.is_empty() {
            return Err(ConfigError::NoSubtypesEnabled);
        }
        for row in &self.rows {
            validate_row(self.game, row)?;
        }
        Ok(())
    }

    pub fn to_query_pairs(&self) -> Vec<(String, String)> {
        let mut pairs = Vec::new();
        let order = registry::ALL_SUBTYPES;
        let mut rows = self.rows.clone();
        rows.sort_by_key(|row| {
            order
                .iter()
                .position(|spec| spec.id == row.subtype)
                .unwrap_or(usize::MAX)
        });

        for row in &rows {
            let spec = registry::subtype_by_id(row.subtype);
            let encoded = match row.target {
                RangeTarget::Answer => format!("{}:out", format_ranges(&row.ranges)),
                RangeTarget::Inputs => format_ranges(&row.ranges),
            };
            pairs.push((row.subtype.as_str().to_string(), encoded));

            for flag in spec.flags {
                if row.flags.contains(flag.key) {
                    pairs.push((format!("{}_{}", row.subtype, flag.key), "1".to_string()));
                }
            }
        }

        pairs.push(("tries".to_string(), self.tries.to_string()));
        pairs.push(("duration".to_string(), self.duration.as_secs().to_string()));
        pairs
    }

    pub fn summary(&self) -> String {
        let mut parts: Vec<String> = self
            .rows
            .iter()
            .map(|row| {
                let spec = registry::subtype_by_id(row.subtype);
                let mut part = spec.label.to_string();
                let ranges = format_ranges(&row.ranges);
                match row.target {
                    RangeTarget::Inputs => part.push_str(&format!(" {ranges}")),
                    RangeTarget::Answer => {
                        let label = spec.answer.map(|a| a.label).unwrap_or("Answer");
                        part.push_str(&format!(" {label} {ranges}"));
                    }
                }
                for flag in spec.flags {
                    if row.flags.contains(flag.key) {
                        part.push_str(&format!(" ({})", flag.label));
                    }
                }
                part
            })
            .collect();

        let tries = match self.tries {
            Tries::Limited(1) => "1 try".to_string(),
            Tries::Limited(count) => format!("{count} tries"),
            Tries::Unlimited => "unlimited tries".to_string(),
        };
        parts.push(tries);
        parts.push(format!("{} seconds", self.duration.as_secs()));
        parts.join(" · ")
    }
}

fn format_ranges(ranges: &[Range]) -> String {
    ranges
        .iter()
        .map(ToString::to_string)
        .collect::<Vec<_>>()
        .join(",")
}

pub fn parse_config(game: &str, pairs: &[(String, String)]) -> Result<GameConfig, ConfigError> {
    let game: GameKind = game.parse()?;

    let mut seen = HashSet::new();
    for (key, _) in pairs {
        if !seen.insert(key.as_str()) {
            return Err(ConfigError::DuplicateParameter(key.clone()));
        }
    }

    let duration = parse_duration(pairs)?;
    let tries = parse_tries(pairs)?;
    if let Some(raw) = param(pairs, "seed") {
        raw.parse::<u64>()
            .map_err(|_| ConfigError::InvalidSeed(raw.to_string()))?;
    }

    let mut rows = Vec::new();
    let mut pending_flags: Vec<(String, SubtypeId, String)> = Vec::new();

    for (key, value) in pairs {
        if let Some((subtype_key, flag_key)) = key.split_once('_') {
            let Some(spec) = registry::subtype_by_key(game, subtype_key) else {
                continue;
            };
            if !spec.flags.iter().any(|flag| flag.key == flag_key) || value != "1" {
                return Err(ConfigError::InvalidFlag { key: key.clone() });
            }
            pending_flags.push((key.clone(), spec.id, flag_key.to_string()));
        }
    }

    for spec in registry::subtypes(game) {
        let Some(raw) = param(pairs, spec.id.as_str()) else {
            continue;
        };
        rows.push(parse_row(spec, raw)?);
    }

    if rows.is_empty() {
        return Err(ConfigError::NoSubtypesEnabled);
    }

    for (key, subtype, flag_key) in pending_flags {
        let row = rows
            .iter_mut()
            .find(|row| row.subtype == subtype)
            .ok_or(ConfigError::InvalidFlag { key })?;
        row.flags.insert(flag_key);
    }

    let config = GameConfig {
        game,
        duration,
        tries,
        rows,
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

fn parse_tries(params: &[(String, String)]) -> Result<Tries, ConfigError> {
    let Some(raw) = param(params, "tries") else {
        return Ok(Tries::Limited(1));
    };

    let count = raw
        .parse::<u32>()
        .map_err(|_| ConfigError::InvalidTries(format!("{raw:?} is not a whole number")))?;
    if count > MAX_TRIES {
        return Err(ConfigError::InvalidTries(format!(
            "{count} is outside the allowed range 0-{MAX_TRIES}"
        )));
    }
    Ok(if count == 0 {
        Tries::Unlimited
    } else {
        Tries::Limited(count)
    })
}

fn parse_row(spec: &'static SubtypeSpec, raw: &str) -> Result<RowConfig, ConfigError> {
    let subtype = spec.id.as_str().to_string();
    let (ranges_part, target_part) = match raw.split_once(':') {
        Some((left, right)) => (left, Some(right)),
        None => (raw, None),
    };

    let target = match target_part {
        None | Some("in") => RangeTarget::Inputs,
        Some("out") => RangeTarget::Answer,
        Some(other) => {
            return Err(ConfigError::InvalidTarget {
                subtype,
                value: other.to_string(),
            })
        }
    };

    if target == RangeTarget::Answer && spec.answer.is_none() {
        return Err(ConfigError::UnsupportedRangeTarget { subtype });
    }

    let parts: Vec<&str> = ranges_part.split(',').collect();
    let expected = match target {
        RangeTarget::Inputs => {
            if parts.len() != 1 && parts.len() != spec.inputs.len() {
                return Err(ConfigError::InvalidRange {
                    field: subtype,
                    reason: RangeErrorReason::WrongRangeCount {
                        expected: spec.inputs.len(),
                        found: parts.len(),
                    },
                });
            }
            spec.inputs.len()
        }
        RangeTarget::Answer => {
            if parts.len() != 1 {
                return Err(ConfigError::InvalidRange {
                    field: subtype,
                    reason: RangeErrorReason::WrongRangeCount {
                        expected: 1,
                        found: parts.len(),
                    },
                });
            }
            1
        }
    };

    let per_variable = expected > 1 && parts.len() > 1;
    let mut ranges = Vec::with_capacity(parts.len());
    for (index, part) in parts.iter().enumerate() {
        let field = if per_variable {
            format!("{subtype}.{}", spec.inputs[index].key)
        } else {
            subtype.clone()
        };
        ranges.push(parse_range(&field, part)?);
    }

    Ok(RowConfig {
        subtype: spec.id,
        target,
        ranges,
        flags: BTreeSet::new(),
    })
}

fn parse_range(field: &str, raw: &str) -> Result<Range, ConfigError> {
    let invalid = |reason| ConfigError::InvalidRange {
        field: field.to_string(),
        reason,
    };

    let Some((min_raw, max_raw)) = raw.split_once('-') else {
        return Err(invalid(RangeErrorReason::NotANumber));
    };
    let min = min_raw
        .parse::<i64>()
        .map_err(|_| invalid(RangeErrorReason::NotANumber))?;
    let max = max_raw
        .parse::<i64>()
        .map_err(|_| invalid(RangeErrorReason::NotANumber))?;

    if min < 0 || max < 0 {
        return Err(invalid(RangeErrorReason::OutOfBounds));
    }
    if min > max {
        return Err(invalid(RangeErrorReason::MinGreaterThanMax));
    }
    Ok(Range { min, max })
}

fn validate_row(game: GameKind, row: &RowConfig) -> Result<(), ConfigError> {
    let spec = registry::subtype_by_id(row.subtype);
    if spec.game != game {
        return Err(ConfigError::UnknownGameType(spec.game.as_str().to_string()));
    }

    for flag in &row.flags {
        if !spec.flags.iter().any(|entry| entry.key == flag) {
            return Err(ConfigError::InvalidFlag {
                key: format!("{}_{}", spec.id, flag),
            });
        }
    }

    let subtype = spec.id.as_str().to_string();
    let expected = match row.target {
        RangeTarget::Inputs => {
            if row.ranges.len() != 1 && row.ranges.len() != spec.inputs.len() {
                return Err(ConfigError::InvalidRange {
                    field: subtype,
                    reason: RangeErrorReason::WrongRangeCount {
                        expected: spec.inputs.len(),
                        found: row.ranges.len(),
                    },
                });
            }
            spec.inputs.len()
        }
        RangeTarget::Answer => {
            let Some(answer) = spec.answer else {
                return Err(ConfigError::UnsupportedRangeTarget { subtype });
            };
            if row.ranges.len() != 1 {
                return Err(ConfigError::InvalidRange {
                    field: subtype,
                    reason: RangeErrorReason::WrongRangeCount {
                        expected: 1,
                        found: row.ranges.len(),
                    },
                });
            }
            check_bounds(&subtype, row.ranges[0], answer.bounds)?;
            registry::prepare_row(row)?;
            return Ok(());
        }
    };

    if expected == 1 || row.ranges.len() == 1 {
        for variable in spec.inputs {
            check_bounds(&subtype, row.ranges[0], variable.bounds)?;
        }
    } else {
        for (index, variable) in spec.inputs.iter().enumerate() {
            check_bounds(
                &format!("{subtype}.{}", variable.key),
                row.ranges[index],
                variable.bounds,
            )?;
        }
    }

    registry::prepare_row(row)?;
    Ok(())
}

fn check_bounds(field: &str, range: Range, bounds: (i64, i64)) -> Result<(), ConfigError> {
    if range.min > range.max {
        return Err(ConfigError::InvalidRange {
            field: field.to_string(),
            reason: RangeErrorReason::MinGreaterThanMax,
        });
    }
    if range.min < bounds.0 || range.max > bounds.1 {
        return Err(ConfigError::InvalidRange {
            field: field.to_string(),
            reason: RangeErrorReason::OutOfBounds,
        });
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn params(pairs: &[(&str, &str)]) -> Vec<(String, String)> {
        pairs
            .iter()
            .map(|(key, value)| ((*key).to_string(), (*value).to_string()))
            .collect()
    }

    #[test]
    fn single_range_applies_to_every_input() {
        let config = parse_config("arithmetic", &params(&[("add", "10-99")])).unwrap();
        assert_eq!(config.rows.len(), 1);
        assert_eq!(config.rows[0].ranges, vec![Range { min: 10, max: 99 }]);
        assert_eq!(config.rows[0].target, RangeTarget::Inputs);
        assert_eq!(config.duration, Duration::from_secs(60));
        assert_eq!(config.tries, Tries::Limited(1));
    }

    #[test]
    fn parses_rows_in_registry_order_and_flags() {
        let config = parse_config(
            "arithmetic",
            &params(&[
                ("mul", "2-20,3-30"),
                ("sub_neg", "1"),
                ("sub", "10-50,1-20"),
                ("add", "1-10"),
            ]),
        )
        .unwrap();
        let ids = config
            .rows
            .iter()
            .map(|row| row.subtype.as_str())
            .collect::<Vec<_>>();
        assert_eq!(ids, vec!["add", "sub", "mul"]);
        assert!(config.rows[1].flags.contains("neg"));
        assert_eq!(config.rows[2].ranges.len(), 2);
    }

    #[test]
    fn canonical_serialization_round_trips() {
        let queries = [
            vec![("add", "10-99"), ("mul", "2-20,2-20"), ("tries", "3")],
            vec![("add", "10-99:in"), ("sub", "1-5,10-20"), ("sub_neg", "1")],
            vec![("div", "2-12,2-12"), ("duration", "90"), ("tries", "0")],
            vec![("len2", "1-20:in"), ("len3", "5-30:out"), ("tries", "0")],
            vec![("pos", "1-50,1-50:in"), ("tries", "2")],
            vec![("pos", "20-80:out")],
        ];
        for query in queries {
            let parsed = parse_config(
                match query[0].0 {
                    "add" | "sub" | "div" => "arithmetic",
                    "len2" | "len3" => "linear-algebra",
                    _ => "bayes",
                },
                &params(&query),
            )
            .unwrap();
            let serialized = parsed.to_query_pairs();
            let reparsed = parse_config(parsed.game.as_str(), &serialized).unwrap();
            assert_eq!(reparsed, parsed);
            assert_eq!(reparsed.to_query_pairs(), serialized);
            assert!(serialized.iter().any(|(key, _)| key == "tries"));
            assert!(serialized.iter().any(|(key, _)| key == "duration"));
        }
    }

    #[test]
    fn rejects_invalid_tries() {
        for raw in ["101", "-1", "x", "1.5"] {
            let error = parse_config("arithmetic", &params(&[("add", "1-10"), ("tries", raw)]))
                .unwrap_err();
            assert!(
                matches!(error, ConfigError::InvalidTries(_)),
                "expected invalid tries for {raw:?}, got {error:?}"
            );
        }
        assert_eq!(
            parse_config("arithmetic", &params(&[("add", "1-10"), ("tries", "0")]))
                .unwrap()
                .tries,
            Tries::Unlimited
        );
        assert_eq!(
            parse_config("arithmetic", &params(&[("add", "1-10"), ("tries", "100")]))
                .unwrap()
                .tries,
            Tries::Limited(100)
        );
    }

    #[test]
    fn rejects_duplicate_keys_orphan_flags_and_invalid_targets() {
        assert_eq!(
            parse_config("arithmetic", &params(&[("add", "1-10"), ("add", "2-20")])).unwrap_err(),
            ConfigError::DuplicateParameter("add".to_string())
        );
        assert_eq!(
            parse_config("arithmetic", &params(&[("add", "1-10"), ("sub_neg", "1")])).unwrap_err(),
            ConfigError::InvalidFlag {
                key: "sub_neg".to_string()
            }
        );
        assert_eq!(
            parse_config("arithmetic", &params(&[("add", "1-10:out")])).unwrap_err(),
            ConfigError::UnsupportedRangeTarget {
                subtype: "add".to_string()
            }
        );
        assert_eq!(
            parse_config("arithmetic", &params(&[("add", "1-10:maybe")])).unwrap_err(),
            ConfigError::InvalidTarget {
                subtype: "add".to_string(),
                value: "maybe".to_string()
            }
        );
        assert_eq!(
            parse_config("arithmetic", &params(&[])).unwrap_err(),
            ConfigError::NoSubtypesEnabled
        );
        assert_eq!(
            parse_config("bayes", &params(&[("duration", "60")])).unwrap_err(),
            ConfigError::NoSubtypesEnabled
        );
        assert_eq!(
            parse_config("linear-algebra", &params(&[("dimension", "2")])).unwrap_err(),
            ConfigError::NoSubtypesEnabled
        );
    }

    #[test]
    fn rejects_wrong_range_counts_and_out_of_bounds() {
        assert_eq!(
            parse_config("arithmetic", &params(&[("add", "1-10,2-20,3-30")])).unwrap_err(),
            ConfigError::InvalidRange {
                field: "add".to_string(),
                reason: RangeErrorReason::WrongRangeCount {
                    expected: 2,
                    found: 3,
                },
            }
        );
        assert_eq!(
            parse_config("arithmetic", &params(&[("add", "1-10,2-20,3-30:out")])).unwrap_err(),
            ConfigError::UnsupportedRangeTarget {
                subtype: "add".to_string()
            }
        );
        assert_eq!(
            parse_config("arithmetic", &params(&[("add", "0-100001")])).unwrap_err(),
            ConfigError::InvalidRange {
                field: "add".to_string(),
                reason: RangeErrorReason::OutOfBounds,
            }
        );
        assert_eq!(
            parse_config("arithmetic", &params(&[("add", "10-5,1-10")])).unwrap_err(),
            ConfigError::InvalidRange {
                field: "add.a".to_string(),
                reason: RangeErrorReason::MinGreaterThanMax,
            }
        );
        assert_eq!(
            parse_config("linear-algebra", &params(&[("len3", "1-2:out")])).unwrap_err(),
            ConfigError::NoValidQuestions {
                subtype: "len3".to_string()
            }
        );
        assert_eq!(
            parse_config("arithmetic", &params(&[("sub", "1-5,10-20")])).unwrap_err(),
            ConfigError::NoValidQuestions {
                subtype: "sub".to_string()
            }
        );
    }

    #[test]
    fn legacy_and_invalid_seeds() {
        assert!(parse_config("arithmetic", &params(&[("add", "1-10"), ("seed", "42")])).is_ok());
        assert_eq!(
            parse_config("arithmetic", &params(&[("add", "1-10"), ("seed", "abc")])).unwrap_err(),
            ConfigError::InvalidSeed("abc".to_string())
        );
        assert!(parse_config(
            "bayes",
            &params(&[("pos", "1-50,1-50"), ("duration", "60"), ("mystery", "yes")])
        )
        .is_ok());
    }
}
