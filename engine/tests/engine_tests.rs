use std::time::Duration;

use engine::{
    create_game, Answer, ArithmeticConfig, ArithmeticOp, BayesConfig, ConfigError, Game,
    GameConfig, GameError, GameStatus, LinearAlgebraConfig, OperandRange, Prompt, Question,
};

fn arithmetic_config(
    addition: Option<OperandRange>,
    multiplication: Option<OperandRange>,
) -> GameConfig {
    GameConfig::Arithmetic(ArithmeticConfig {
        addition,
        subtraction: None,
        multiplication,
        division: None,
        duration: Duration::from_secs(60),
    })
}

fn simple_arithmetic() -> GameConfig {
    arithmetic_config(Some(OperandRange::new(1, 1)), None)
}

fn start_game(config: GameConfig, seed: u64) -> Box<dyn Game> {
    let mut game = create_game(config, seed).unwrap();
    game.start(Duration::ZERO);
    game
}

fn prompts(game: &mut dyn Game, submissions: usize) -> Vec<Prompt> {
    let mut result = vec![game.current_question().unwrap().prompt.clone()];
    for index in 0..submissions {
        let answer = game
            .submit_answer("0", Duration::from_millis(index as u64))
            .unwrap();
        result.push(answer.next_question.unwrap().prompt);
    }
    result
}

#[test]
fn seeded_generation_is_reproducible() {
    let config = || {
        arithmetic_config(
            Some(OperandRange::new(1, 100)),
            Some(OperandRange::new(1, 20)),
        )
    };

    let mut first = start_game(config(), 42);
    let mut second = start_game(config(), 42);
    assert_eq!(prompts(first.as_mut(), 50), prompts(second.as_mut(), 50));

    let mut different = start_game(config(), 43);
    let mut same_seed_again = start_game(config(), 42);
    assert_ne!(
        prompts(same_seed_again.as_mut(), 50),
        prompts(different.as_mut(), 50)
    );
}

#[test]
fn arithmetic_operands_respect_configured_ranges() {
    let mut game = start_game(
        arithmetic_config(
            Some(OperandRange::new(10, 20)),
            Some(OperandRange::new(3, 4)),
        ),
        7,
    );

    let mut seen_add = false;
    let mut seen_mul = false;

    for index in 0..200 {
        let Prompt::Arithmetic {
            left,
            operator,
            right,
        } = &game.current_question().unwrap().prompt
        else {
            panic!("expected arithmetic prompt");
        };

        let (min, max) = match operator {
            ArithmeticOp::Add => {
                seen_add = true;
                (10, 20)
            }
            ArithmeticOp::Multiply => {
                seen_mul = true;
                (3, 4)
            }
            other => panic!("unexpected operation {other:?}"),
        };
        assert!((min..=max).contains(left));
        assert!((min..=max).contains(right));

        game.submit_answer("0", Duration::from_millis(index))
            .unwrap();
    }

    assert!(seen_add);
    assert!(seen_mul);
}

#[test]
fn bayes_prompts_have_integer_percentage_answers() {
    let mut game = start_game(
        GameConfig::Bayes(BayesConfig {
            duration: Duration::from_secs(60),
        }),
        99,
    );

    for index in 0..200 {
        let Question { prompt, .. } = game.current_question().unwrap().clone();
        let Prompt::Bayes {
            population,
            with_condition,
            true_positives,
            without_condition,
            false_positives,
        } = prompt
        else {
            panic!("expected Bayes prompt");
        };

        assert_eq!(with_condition + without_condition, population);
        assert!(true_positives <= with_condition);
        assert!(false_positives <= without_condition);
        assert!(true_positives + false_positives > 0);

        let numerator = u64::from(true_positives) * 100;
        let denominator = u64::from(true_positives + false_positives);
        assert_eq!(
            numerator % denominator,
            0,
            "posterior is not a whole percentage"
        );
        let percentage = numerator / denominator;
        assert!((5..=95).contains(&percentage));

        let result = game
            .submit_answer(&percentage.to_string(), Duration::from_millis(index))
            .unwrap();
        assert!(result.correct);
    }
}

#[test]
fn linear_algebra_vectors_have_exact_integer_norms() {
    for dimension in [2_u8, 3_u8] {
        let mut game = start_game(
            GameConfig::LinearAlgebra(LinearAlgebraConfig {
                dimension,
                duration: Duration::from_secs(60),
            }),
            1234 + u64::from(dimension),
        );

        for index in 0..100 {
            let Prompt::VectorLength { components } =
                game.current_question().unwrap().prompt.clone()
            else {
                panic!("expected vector prompt");
            };

            assert_eq!(components.len(), dimension as usize);
            assert!(components.iter().any(|component| *component != 0));

            let squared: i64 = components
                .iter()
                .map(|component| component * component)
                .sum();
            let norm = integer_sqrt(squared).expect("norm must be an integer");
            let result = game
                .submit_answer(&norm.to_string(), Duration::from_millis(index))
                .unwrap();
            assert!(result.correct);
            assert_eq!(result.expected, Answer::Integer(norm));
        }
    }
}

#[test]
fn scoring_and_counters_are_correct() {
    let mut game = start_game(simple_arithmetic(), 1);

    let first = game.submit_answer("2", Duration::from_millis(100)).unwrap();
    assert!(first.correct);
    assert_eq!(first.state.score, 1);
    assert_eq!(first.state.attempted, 1);
    assert_eq!(first.state.correct, 1);
    assert_eq!(first.state.incorrect, 0);

    let second = game.submit_answer("3", Duration::from_millis(200)).unwrap();
    assert!(!second.correct);
    assert_eq!(second.expected, Answer::Integer(2));
    assert_eq!(second.state.score, 1);
    assert_eq!(second.state.attempted, 2);
    assert_eq!(second.state.correct, 1);
    assert_eq!(second.state.incorrect, 1);
}

#[test]
fn timing_start_tick_and_finish_are_enforced() {
    let mut game = create_game(simple_arithmetic(), 1).unwrap();
    assert_eq!(game.state().status, GameStatus::NotStarted);
    assert_eq!(
        game.submit_answer("2", Duration::ZERO).unwrap_err(),
        GameError::GameNotStarted
    );

    game.start(Duration::from_secs(100));
    assert_eq!(game.state().status, GameStatus::Running);
    assert_eq!(game.state().remaining, Duration::from_secs(60));

    let mid = game.tick(Duration::from_secs(130));
    assert_eq!(mid.status, GameStatus::Running);
    assert_eq!(mid.elapsed, Duration::from_secs(30));
    assert_eq!(mid.remaining, Duration::from_secs(30));

    let result = game.submit_answer("2", Duration::from_secs(130)).unwrap();
    assert!(result.correct);

    let finished = game.tick(Duration::from_secs(160));
    assert_eq!(finished.status, GameStatus::Finished);
    assert_eq!(finished.remaining, Duration::ZERO);
    assert!(game.is_finished());

    assert_eq!(
        game.submit_answer("2", Duration::from_secs(161))
            .unwrap_err(),
        GameError::SubmittedAfterEndTime
    );
}

#[test]
fn late_answer_without_a_prior_tick_is_rejected() {
    let mut game = start_game(simple_arithmetic(), 1);
    assert_eq!(
        game.submit_answer("2", Duration::from_secs(60))
            .unwrap_err(),
        GameError::SubmittedAfterEndTime
    );
    assert_eq!(game.state().status, GameStatus::Finished);
}

#[test]
fn malformed_answers_do_not_change_score_or_counters() {
    let mut game = start_game(simple_arithmetic(), 1);
    let before = game.state();

    for raw in ["", "-", ".", "1,000", "1e3", " 2", "2 ", "2.2.2"] {
        assert!(matches!(
            game.submit_answer(raw, Duration::from_millis(1)),
            Err(GameError::InvalidAnswerFormat(_))
        ));
    }

    assert_eq!(game.state().score, before.score);
    assert_eq!(game.state().attempted, before.attempted);
    assert_eq!(game.state().correct, before.correct);
    assert_eq!(game.state().incorrect, before.incorrect);
}

#[test]
fn decimal_input_can_match_integer_answers() {
    let mut game = start_game(simple_arithmetic(), 1);
    let result = game.submit_answer("2.0", Duration::from_millis(1)).unwrap();
    assert!(result.correct);
    assert_eq!(result.submitted, Answer::parse("2.0").unwrap());
}

#[test]
fn create_game_rejects_invalid_configs() {
    let invalid = GameConfig::Arithmetic(ArithmeticConfig {
        addition: None,
        subtraction: None,
        multiplication: None,
        division: None,
        duration: Duration::from_secs(60),
    });

    assert_eq!(
        create_game(invalid, 1).err(),
        Some(ConfigError::NoOperationsEnabled)
    );
}

fn integer_sqrt(value: i64) -> Option<i64> {
    if value < 0 {
        return None;
    }
    let mut candidate = 0_i64;
    while candidate * candidate < value {
        candidate += 1;
    }
    (candidate * candidate == value).then_some(candidate)
}
