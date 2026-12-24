use std::time::Duration;

use engine::{
    create_game, hint_for, parse_config, subtypes, Answer, AnswerResult, ConfigError, Game,
    GameConfig, GameError, GameKind, GameStatus, Prompt, Question, SkipResult, TriesLeft,
};

fn params(pairs: &[(&str, &str)]) -> Vec<(String, String)> {
    pairs
        .iter()
        .map(|(key, value)| ((*key).to_string(), (*value).to_string()))
        .collect()
}

fn config(game: &str, pairs: &[(&str, &str)]) -> GameConfig {
    parse_config(game, &params(pairs)).unwrap()
}

fn start(config: GameConfig, seed: u64) -> Box<dyn Game> {
    let mut game = create_game(config, seed).unwrap();
    game.start(Duration::ZERO);
    game
}

fn expected_answer(question: &Question) -> Answer {
    match &question.prompt {
        Prompt::Arithmetic {
            left,
            operator,
            right,
        } => Answer::Integer(match operator {
            engine::ArithmeticOp::Add => left + right,
            engine::ArithmeticOp::Subtract => left - right,
            engine::ArithmeticOp::Multiply => left * right,
            engine::ArithmeticOp::Divide => {
                assert_eq!(left % right, 0, "division must be exact");
                left / right
            }
        }),
        Prompt::Bayes {
            true_positives,
            false_positives,
            ..
        } => {
            let numerator = 100 * i64::from(*true_positives);
            let denominator = i64::from(*true_positives + *false_positives);
            assert_eq!(numerator % denominator, 0, "posterior must be exact");
            Answer::Integer(numerator / denominator)
        }
        Prompt::VectorLength { components } => {
            let squared: i64 = components
                .iter()
                .map(|component| component * component)
                .sum();
            let norm = squared.isqrt();
            assert_eq!(norm * norm, squared, "norm must be an integer");
            Answer::Integer(norm)
        }
    }
}

fn correct_answer(game: &dyn Game) -> String {
    expected_answer(game.current_question().unwrap()).to_string()
}

#[test]
fn seeded_generation_is_reproducible() {
    let config = || config("arithmetic", &[("add", "1-100"), ("mul", "1-20")]);
    let mut first = start(config(), 42);
    let mut second = start(config(), 42);
    let mut other = start(config(), 43);

    let mut first_prompts = vec![first.current_question().unwrap().prompt.clone()];
    let mut second_prompts = vec![second.current_question().unwrap().prompt.clone()];
    let mut other_prompts = vec![other.current_question().unwrap().prompt.clone()];
    for index in 0..50 {
        let answer = correct_answer(first.as_ref());
        first
            .submit_answer(&answer, Duration::from_millis(index))
            .unwrap();
        let answer = correct_answer(second.as_ref());
        second
            .submit_answer(&answer, Duration::from_millis(index))
            .unwrap();
        let _ = other
            .submit_answer("0", Duration::from_millis(index))
            .unwrap();
        first_prompts.push(first.current_question().unwrap().prompt.clone());
        second_prompts.push(second.current_question().unwrap().prompt.clone());
        other_prompts.push(other.current_question().unwrap().prompt.clone());
    }
    assert_eq!(first_prompts, second_prompts);
    assert_ne!(first_prompts, other_prompts);
}

#[test]
fn question_sequence_is_independent_of_retry_and_skip_history() {
    let cfg = config(
        "arithmetic",
        &[("add", "1-50"), ("mul", "2-20"), ("tries", "3")],
    );
    let mut retrying = start(cfg.clone(), 777);
    let mut skipping = start(cfg, 777);
    let mut single_try = start(
        config(
            "arithmetic",
            &[("add", "1-50"), ("mul", "2-20"), ("tries", "1")],
        ),
        777,
    );

    let mut retry_prompts = Vec::new();
    let mut skip_prompts = Vec::new();
    let mut single_prompts = Vec::new();

    for index in 0..20 {
        retry_prompts.push(retrying.current_question().unwrap().prompt.clone());
        skip_prompts.push(skipping.current_question().unwrap().prompt.clone());
        single_prompts.push(single_try.current_question().unwrap().prompt.clone());

        let now = Duration::from_millis(index * 10);
        assert!(matches!(
            retrying.submit_answer("999", now).unwrap(),
            AnswerResult::Incorrect {
                tries_left: TriesLeft::Limited(2)
            }
        ));
        assert!(matches!(
            retrying.submit_answer("998", now).unwrap(),
            AnswerResult::Incorrect {
                tries_left: TriesLeft::Limited(1)
            }
        ));
        let answer = correct_answer(retrying.as_ref());
        assert_eq!(
            retrying.submit_answer(&answer, now).unwrap(),
            AnswerResult::Correct { first_try: false }
        );

        assert!(matches!(skipping.skip(now).unwrap(), SkipResult { .. }));

        let answer = correct_answer(single_try.as_ref());
        assert_eq!(
            single_try.submit_answer(&answer, now).unwrap(),
            AnswerResult::Correct { first_try: true }
        );
    }

    assert_eq!(retry_prompts, skip_prompts);
    assert_eq!(retry_prompts, single_prompts);
}

#[test]
fn arithmetic_operands_respect_ranges_and_division_is_exact() {
    let mut game = start(
        config(
            "arithmetic",
            &[
                ("add", "10-20"),
                ("sub", "5-15"),
                ("mul", "2-4"),
                ("div", "2-12,2-12"),
            ],
        ),
        7,
    );

    for index in 0..300 {
        let question = game.current_question().unwrap().clone();
        let Prompt::Arithmetic {
            left,
            operator,
            right,
        } = &question.prompt
        else {
            panic!("expected arithmetic prompt");
        };
        assert!(!question.answer_may_be_negative);
        match operator {
            engine::ArithmeticOp::Add => {
                assert!((10..=20).contains(left));
                assert!((10..=20).contains(right));
            }
            engine::ArithmeticOp::Subtract => {
                assert!((5..=15).contains(left));
                assert!((5..=15).contains(right));
                assert!(left >= right);
            }
            engine::ArithmeticOp::Multiply => {
                assert!((2..=4).contains(left));
                assert!((2..=4).contains(right));
            }
            engine::ArithmeticOp::Divide => {
                assert!((2..=12).contains(right));
                assert!((4..=144).contains(left));
                assert_eq!(left % right, 0);
            }
        }
        let answer = expected_answer(&question).to_string();
        assert_eq!(
            game.submit_answer(&answer, Duration::from_millis(index))
                .unwrap(),
            AnswerResult::Correct { first_try: true }
        );
    }
}

#[test]
fn subtraction_neg_flag_allows_negative_answers_and_relaxes_feasibility() {
    assert_eq!(
        parse_config("arithmetic", &params(&[("sub", "1-5,10-20")]),).unwrap_err(),
        ConfigError::NoValidQuestions {
            subtype: "sub".to_string()
        }
    );

    let mut game = start(
        config("arithmetic", &[("sub", "1-5,10-20"), ("sub_neg", "1")]),
        11,
    );
    let mut saw_negative = false;
    for index in 0..100 {
        let question = game.current_question().unwrap().clone();
        assert!(question.answer_may_be_negative);
        let Prompt::Arithmetic {
            left,
            operator: engine::ArithmeticOp::Subtract,
            right,
        } = question.prompt
        else {
            panic!("expected subtraction");
        };
        assert!((1..=5).contains(&left));
        assert!((10..=20).contains(&right));
        if left < right {
            saw_negative = true;
        }
        let answer = expected_answer(&question).to_string();
        game.submit_answer(&answer, Duration::from_millis(index))
            .unwrap();
    }
    assert!(saw_negative);
}

#[test]
fn bayes_inputs_and_answer_targets_are_exact() {
    for (query, check) in [
        (vec![("pos", "1-50,1-50:in")], 0_i64..=0),
        (vec![("pos", "20-80:out")], 20..=80),
    ] {
        let pairs = params(&query);
        let mut game = start(parse_config("bayes", &pairs).unwrap(), 99);
        for index in 0..200 {
            let question = game.current_question().unwrap().clone();
            let Prompt::Bayes {
                population,
                with_condition,
                true_positives,
                without_condition,
                false_positives,
            } = question.prompt
            else {
                panic!("expected Bayes prompt");
            };
            assert_eq!(with_condition + without_condition, population);
            assert!(population <= 10_000);
            assert!(true_positives > 0 && false_positives > 0);
            assert!(with_condition > true_positives);
            assert!(without_condition > false_positives);
            if query[0].0 == "pos" && query[0].1.ends_with(":out") {
                let expected = expected_answer(&question);
                let Answer::Integer(percentage) = expected else {
                    panic!("expected integer");
                };
                assert!(check.contains(&percentage));
            } else {
                assert!((1..=50).contains(&true_positives));
                assert!((1..=50).contains(&false_positives));
            }
            let answer = expected_answer(&question).to_string();
            assert_eq!(
                game.submit_answer(&answer, Duration::from_millis(index))
                    .unwrap(),
                AnswerResult::Correct { first_try: true }
            );
        }
    }
}

#[test]
fn linear_algebra_targets_are_respected() {
    let cases = [
        ("len2", "1-20:in", true),
        ("len2", "5-50:out", false),
        ("len3", "1-20:in", true),
        ("len3", "3-30:out", false),
    ];
    for (subtype, value, inputs_target) in cases {
        let mut game = start(config("linear-algebra", &[(subtype, value)]), 1234);
        for index in 0..100 {
            let question = game.current_question().unwrap().clone();
            let Prompt::VectorLength { components } = &question.prompt else {
                panic!("expected vector prompt");
            };
            assert_eq!(components.len(), if subtype == "len2" { 2 } else { 3 });
            assert!(components.iter().all(|component| *component != 0));
            let expected = expected_answer(&question);
            let Answer::Integer(norm) = expected else {
                panic!("expected integer norm");
            };
            if inputs_target {
                assert!(components
                    .iter()
                    .all(|component| (1..=20).contains(&component.abs())));
            } else {
                let (min, max) = if subtype == "len2" { (5, 50) } else { (3, 30) };
                assert!((min..=max).contains(&norm));
            }
            assert_eq!(
                game.submit_answer(&norm.to_string(), Duration::from_millis(index))
                    .unwrap(),
                AnswerResult::Correct { first_try: true }
            );
        }
    }
}

#[test]
fn tries_are_counted_and_invalid_input_does_not_consume_a_try() {
    let mut game = start(config("arithmetic", &[("add", "1-1"), ("tries", "3")]), 1);
    let before = game.state();
    for raw in ["", "-", ".", "1,000", "1e3", " 2", "2 ", "2.2.2"] {
        assert_eq!(
            game.submit_answer(raw, Duration::from_millis(1))
                .unwrap_err(),
            GameError::InvalidAnswerFormat(raw.to_string())
        );
    }
    assert_eq!(game.state().total_guesses, before.total_guesses);
    assert_eq!(game.state().tries_left, TriesLeft::Limited(3));

    let first_question = game.current_question().unwrap().prompt.clone();
    assert!(matches!(
        game.submit_answer("999", Duration::from_millis(2)).unwrap(),
        AnswerResult::Incorrect {
            tries_left: TriesLeft::Limited(2)
        }
    ));
    assert_eq!(game.current_question().unwrap().prompt, first_question);
    assert!(matches!(
        game.submit_answer("998", Duration::from_millis(3)).unwrap(),
        AnswerResult::Incorrect {
            tries_left: TriesLeft::Limited(1)
        }
    ));
    assert_eq!(game.current_question().unwrap().prompt, first_question);
    assert_eq!(
        game.submit_answer("2.0", Duration::from_millis(4)).unwrap(),
        AnswerResult::Correct { first_try: false }
    );
    let state = game.state();
    assert_eq!(state.score, 1);
    assert_eq!(state.questions_attempted, 1);
    assert_eq!(state.questions_correct, 1);
    assert_eq!(state.first_try_correct, 0);
    assert_eq!(state.total_guesses, 3);
    assert_eq!(state.tries_left, TriesLeft::Limited(3));
}

#[test]
fn exhausted_and_unlimited_tries_behave_as_specified() {
    let mut single = start(config("arithmetic", &[("add", "1-1"), ("tries", "1")]), 1);
    assert_eq!(
        single
            .submit_answer("99", Duration::from_millis(1))
            .unwrap(),
        AnswerResult::Exhausted {
            correct_answer: Answer::Integer(2)
        }
    );
    assert_eq!(single.state().questions_incorrect, 1);
    assert_eq!(single.state().questions_attempted, 1);

    let mut unlimited = start(config("arithmetic", &[("add", "1-1"), ("tries", "0")]), 1);
    let question = unlimited.current_question().unwrap().prompt.clone();
    for _ in 0..10 {
        assert!(matches!(
            unlimited
                .submit_answer("99", Duration::from_millis(1))
                .unwrap(),
            AnswerResult::Incorrect {
                tries_left: TriesLeft::Unlimited
            }
        ));
        assert_eq!(unlimited.current_question().unwrap().prompt, question);
    }
    assert_eq!(unlimited.state().questions_attempted, 0);
    assert_eq!(unlimited.state().total_guesses, 10);
    assert_eq!(
        unlimited
            .submit_answer("2", Duration::from_millis(2))
            .unwrap(),
        AnswerResult::Correct { first_try: false }
    );
    assert_eq!(unlimited.state().first_try_correct, 0);
}

#[test]
fn skip_counts_as_incorrect_and_returns_the_answer() {
    let mut game = start(config("arithmetic", &[("add", "1-1"), ("tries", "0")]), 1);
    assert_eq!(
        game.skip(Duration::from_millis(1)).unwrap(),
        SkipResult {
            correct_answer: Answer::Integer(2)
        }
    );
    let state = game.state();
    assert_eq!(state.questions_attempted, 1);
    assert_eq!(state.questions_incorrect, 1);
    assert_eq!(state.questions_skipped, 1);
    assert_eq!(state.score, 0);
    assert_eq!(state.total_guesses, 0);
    assert_eq!(
        state.questions_correct + state.questions_incorrect,
        state.questions_attempted
    );
}

#[test]
fn timing_and_late_rejections_apply_to_submit_and_skip() {
    let mut game = create_game(config("arithmetic", &[("add", "1-1")]), 1).unwrap();
    assert_eq!(game.state().status, GameStatus::NotStarted);
    assert_eq!(
        game.submit_answer("2", Duration::ZERO).unwrap_err(),
        GameError::GameNotStarted
    );
    assert_eq!(
        game.skip(Duration::ZERO).unwrap_err(),
        GameError::GameNotStarted
    );

    game.start(Duration::from_secs(100));
    let mid = game.tick(Duration::from_secs(130));
    assert_eq!(mid.status, GameStatus::Running);
    assert_eq!(mid.elapsed, Duration::from_secs(30));
    assert_eq!(mid.remaining, Duration::from_secs(30));

    let finished = game.tick(Duration::from_secs(160));
    assert_eq!(finished.status, GameStatus::Finished);
    assert_eq!(finished.remaining, Duration::ZERO);
    assert!(game.is_finished());
    assert_eq!(
        game.submit_answer("2", Duration::from_secs(161))
            .unwrap_err(),
        GameError::SubmittedAfterEndTime
    );
    assert_eq!(
        game.skip(Duration::from_secs(161)).unwrap_err(),
        GameError::SubmittedAfterEndTime
    );
}

#[test]
fn in_progress_question_at_timeout_keeps_guesses_without_attempting() {
    let mut game = start(config("arithmetic", &[("add", "1-1"), ("tries", "3")]), 1);
    assert!(matches!(
        game.submit_answer("999", Duration::from_millis(1)).unwrap(),
        AnswerResult::Incorrect { .. }
    ));
    let state = game.tick(Duration::from_secs(60));
    assert_eq!(state.status, GameStatus::Finished);
    assert_eq!(state.questions_attempted, 0);
    assert_eq!(state.total_guesses, 1);
}

#[test]
fn counters_and_registry_hints_are_consistent() {
    let all: Vec<_> = GameKind::ALL
        .iter()
        .flat_map(|game| subtypes(*game))
        .collect();
    assert_eq!(all.len(), 7);
    for spec in all {
        if spec.game == GameKind::Arithmetic {
            assert!(hint_for(spec.id).is_none());
        } else {
            let hint = hint_for(spec.id).unwrap();
            assert!(!hint.steps.is_empty());
            assert!(!hint.example.working.is_empty());
        }
    }

    assert_eq!(
        parse_config("geometry", &[]).unwrap_err(),
        ConfigError::UnknownGameType("geometry".to_string())
    );
    assert_eq!(
        parse_config("linear-algebra", &params(&[("len3", "1-2:out")])).unwrap_err(),
        ConfigError::NoValidQuestions {
            subtype: "len3".to_string()
        }
    );
}
