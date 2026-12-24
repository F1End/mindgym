#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Hint {
    pub title: &'static str,
    pub steps: &'static [&'static str],
    pub example: HintExample,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HintExample {
    pub problem: &'static str,
    pub working: &'static [&'static str],
    pub answer: &'static str,
}

pub const HINT_LEN2: Hint = Hint {
    title: "Length of a 2D vector",
    steps: &[
        "Square each component.",
        "Add the squares together.",
        "Take the square root of the sum. That is the length.",
    ],
    example: HintExample {
        problem: "v = (3, 4)",
        working: &["3² = 9, 4² = 16", "9 + 16 = 25", "√25 = 5"],
        answer: "5",
    },
};

pub const HINT_LEN3: Hint = Hint {
    title: "Length of a 3D vector",
    steps: &[
        "Square each of the three components.",
        "Add the three squares together.",
        "Take the square root of the sum. That is the length.",
    ],
    example: HintExample {
        problem: "v = (1, 2, 2)",
        working: &["1 + 4 + 4 = 9", "√9 = 3"],
        answer: "3",
    },
};

pub const HINT_POS: Hint = Hint {
    title: "Chance of the condition after a positive test",
    steps: &[
        "Ignore everyone who tested negative. Only people who tested positive matter.",
        "Count all the positives: true positives (sick, tested positive) plus false positives (healthy, tested positive).",
        "Divide the true positives by all the positives, then multiply by 100 to get a percentage.",
    ],
    example: HintExample {
        problem: "10 sick people and 10 healthy people test positive",
        working: &["10 + 10 = 20 positives", "10 ÷ 20 = 0.5"],
        answer: "50%",
    },
};
