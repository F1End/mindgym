# MVP Design (v2)

> **Version note.** This document supersedes `MVP_design_1.txt` and is written to be buildable from scratch. It adds four capabilities to v1:
>
> 1. **Per-subtype settings rows** instead of fixed difficulty bundles (Sections 4, 9, 13.2).
> 2. **Input-or-answer range targeting** for Bayes and Linear Algebra (Section 9.2).
> 3. **Configurable tries per question**, with `0` meaning unlimited, plus Skip (Section 12).
> 4. **Click/tap hints** explaining non-arithmetic exercises (Sections 9.7, 13.4).
>
> A change-only companion for updating the existing code is in `DESIGN_CHANGES_v1_to_v2.md`.

---

## 1. Goal

Build a minimalist, fast web application for short skill-training games, inspired by Zetamac's arithmetic game.

The MVP contains three game types:

1. **Arithmetic**
2. **Bayes**
3. **Linear Algebra**

Each game type is made of one or more **subtypes** (e.g. Arithmetic has addition, subtraction, multiplication, division). The player chooses which subtypes are active and what number ranges they use. There are no fixed difficulty levels.

The application should work well on desktop, tablet, and mobile.

The stack is pure Rust: a **Leptos/Wasm** frontend built on top of a shared, framework-agnostic game engine crate, deployed as a static client-side-rendered (CSR) application — no backend server required for the MVP. A minimal Axum backend was part of an earlier iteration of this design and remains documented (Section 3) as a ready-to-adopt future option, but is not part of the current build.

---

## 2. Core Architectural Principle

The **game engine must be completely independent of the web framework and frontend**.

```text
                 Web application
                  (static CSR)
                       |
                  Leptos/Wasm
                       |
                Game interface
                       |
                 Game engine
                       |
        +---------------+---------------+
        |               |               |
    Arithmetic        Bayes       Linear Algebra
        |               |               |
     subtypes        subtypes        subtypes
```

The game engine is a plain Rust crate, independent of Leptos, compiled to `wasm32` and linked into the Leptos frontend for config parsing, question generation, answer validation, and scoring — all in-browser.

The engine's native-compilation target (used by an earlier Axum-based design for server-side config validation, Section 3) is not exercised in the current MVP, but nothing about the engine's design assumes a browser.

The game engine must not know about:

- HTTP
- Axum
- Leptos
- HTML
- browser APIs

Keeping the engine free of Axum- and Leptos-specific types keeps it trivially unit-testable outside a browser (Section 16), keeps game logic from leaking into the UI layer, and makes Section 3's future Axum option a drop-in addition rather than a rewrite.

**New in v2:** the engine also publishes a **subtype registry** (Section 9.1) describing every subtype's variables, bounds, defaults, flags, and hint. The frontend renders the settings form from that registry, so adding a subtype later is an engine-only change.

---

## 3. Server (not used in the MVP — documented for future migration)

> **Status: not part of the current architecture.** The MVP is a static, server-less Leptos/Wasm application. This section preserves the original Axum-based design so that adding a backend later does not require rediscovering these decisions. Nothing here should be built for the MVP.

### Why a server might be added later

Candidate reasons, none of which are current requirements:

- a lightweight server-side check on `GameConfig` before the Wasm bundle downloads;
- server-generated seeds, if client-generated randomness ever cannot be trusted (e.g. leaderboard integrity);
- shortlinks for sharing a specific seeded game;
- any feature from Section 18's out-of-scope list (accounts, persistence, leaderboards, multiplayer).

### Original design, preserved

Use **Axum** as the Rust web server, intentionally thin:

- serve the application and static assets
- route game URLs
- parse and validate game configuration
- perform server-side rendering if needed by the chosen frontend

The server would **not** maintain game sessions: no database, authentication, accounts, Redis, WebSockets, or game API endpoints.

A typical request:

```text
GET /play/arithmetic?add=99-999,99-999&mul=10-99,10-99&tries=1&duration=60
```

The server would parse this into a typed `GameConfig`, using the engine crate compiled *natively* purely for validation, then hand off (static Wasm bundle + validated config + seed) to the browser as in Section 8's server-seed variant. The server would never run the engine as a game.

### Migration path, if adopted

1. Add a `server` crate to the workspace (Section 19 reserves this slot) depending on `engine` natively.
2. Move config parsing behind a server route; client-side parsing stays useful during Wasm boot regardless.
3. Switch seed generation from client-side to server-side (Section 8).
4. Deploy the server instead of / in front of the static host.

No changes to `engine`, the games, or the core Leptos UI would be required.

---

## 4. Game Configuration and URLs

The URL represents the **game configuration**, not a server-side game instance. Configuration is human-readable and shareable.

### 4.1 Typed model

```rust
pub struct GameConfig {
    pub game: GameKind,            // Arithmetic | Bayes | LinearAlgebra
    pub duration: Duration,        // default 60 s, valid 5..=600
    pub tries: Tries,              // default Limited(1)
    pub rows: Vec<RowConfig>,      // one per ENABLED subtype, in registry order
}

pub enum Tries { Limited(u32), Unlimited }   // Limited(n): 1 <= n <= 100

pub struct RowConfig {
    pub subtype: SubtypeId,
    pub target: RangeTarget,       // Inputs (default) | Answer
    pub ranges: Vec<Range>,        // see 4.2 for length rules
    pub flags: BTreeSet<String>,   // enabled flag keys, e.g. "neg"
}

pub enum RangeTarget { Inputs, Answer }
pub struct Range { pub min: i64, pub max: i64 }
```

`GameConfig` is deliberately **generic over games and subtypes**. There are no per-game config structs (`ArithmeticConfig` etc.); a row is just "subtype + ranges + target + flags", interpreted through that subtype's registry entry (Section 9.1). This is what lets the parser, serializer, and settings form be written once.

A subtype is **enabled** if and only if it has a row. At least one row is required.

### 4.2 URL grammar

```text
row param     = <subtype-id> "=" range *( "," range ) [ ":" target ]
flag param    = <subtype-id> "_" <flag-key> "=" "1"
common params = duration=<seconds> | tries=<n> | seed=<u64>
range         = <int> "-" <int>
target        = "in" | "out"          (default: "in")
```

Rules:

- **Presence enables.** `add=10-99` enables addition.
- **`:in`** (default) means the ranges constrain the subtype's **input variables**, in the order the registry lists them. **`:out`** means a single range constrains the **answer**.
- **Range count.** For `:in`, give either **one** range (applied to every input variable) or **exactly as many ranges as the subtype has input variables**. For `:out`, give exactly one. Anything else is `InvalidRange { reason: WrongRangeCount }`.
- **`:out` is only valid** for subtypes whose registry entry declares an answer range (Bayes and Linear Algebra in the MVP). Otherwise `UnsupportedRangeTarget`.
- **Flags** are `<subtype-id>_<flag-key>=1`, e.g. `sub_neg=1`. A recognized flag whose subtype has no row is `InvalidFlag`.
- **Ranges use non-negative integers**, so `-` is unambiguous as the separator. (Negative *values* in questions, e.g. vector components, are produced by the generator, never configured.)
- **`tries`**: integer `0..=100`. `0` means `Tries::Unlimited`; `1..=100` is `Limited(n)`. Default `1`.
- **`duration`**: integer seconds, `5..=600`, default `60`.
- **`seed`**: optional `u64`, see Section 8.
- **Duplicate keys** are `DuplicateParameter`. **Unknown keys** are ignored.

### 4.3 Examples

```text
/play/arithmetic?add=10-99,10-99&mul=2-20,2-20&tries=3&duration=60
/play/arithmetic?add=10-99&sub=10-99&sub_neg=1&div=2-12,2-12&tries=1&duration=90
/play/linear-algebra?len2=1-20:in&len3=5-30:out&tries=0&duration=60
/play/bayes?pos=1-50,1-50:in&tries=2&duration=60
/play/bayes?pos=20-80:out&tries=1&duration=60
```

- First: addition with both operands 10–99, multiplication with both operands 2–20, three tries, 60 s.
- Second: `add=10-99` applies the range to both operands; subtraction may produce negative answers; division uses divisor and quotient 2–12.
- Third: 2D vectors with components 1–20; 3D vectors whose **length** is 5–30; unlimited tries.
- Fourth: Bayes with true-positive and false-positive counts each 1–50.
- Fifth: Bayes whose **answer percentage** is 20–80.

### 4.4 Canonical serialization

`GameConfig::to_query_pairs()` produces a canonical query: rows in registry order, then flags, then `tries`, then `duration`. Ranges collapse to a single range when all input ranges are equal; `:in` is omitted; `tries` and `duration` are always written. Parsing then serializing a valid config, and serializing then parsing, must both round-trip (Section 16).

The settings form (Section 13.2) and the "copy link" feature use this serializer, so the engine is the only place that knows the URL format.

### 4.5 Configuration principles

- Missing parameters use defaults (`duration`, `tries`); rows have no defaults, because enabling is explicit.
- Invalid parameters produce a clear `ConfigError` (Section 21.1).
- Unknown parameters are ignored.
- Configuration is validated before creating the game, including **feasibility** (Section 9.2): a row that cannot generate any question is rejected with `NoValidQuestions`.
- The game engine never parses URLs. The frontend decodes the URL into `(key, value)` pairs; the engine parses and validates those pairs.
- There is **no generic difficulty setting**. A URL with no rows is `NoSubtypesEnabled`.

### 4.6 Presets

Presets are plain data (a list of query strings per game) owned by the frontend, shown as chips on the settings screen. Selecting one fills the form; it does not start a game. Presets are not part of the engine. Suggested initial presets:

| Game | Name | Query |
|---|---|---|
| Arithmetic | Easy | `add=10-99&mul=2-20&tries=1&duration=60` |
| Arithmetic | Hard | `add=99-999&mul=10-99&tries=1&duration=60` |
| Linear algebra | 2D | `len2=1-20&tries=1&duration=60` |
| Linear algebra | 3D | `len3=1-20&tries=1&duration=60` |
| Bayes | Default | `pos=1-50,1-50&tries=1&duration=60` |

---

## 5. Game State

Game state lives in the browser.

```text
GameConfig
    |
    v
GameState
    |
    +-- status (NotStarted / Running / Finished)
    +-- current question
    +-- tries left on the current question
    +-- score
    +-- questions resolved (attempted)
    +-- questions correct / incorrect / skipped
    +-- first-try correct
    +-- total guesses
    +-- elapsed / remaining time
```

There is no server to know that a particular game is running. Refreshing a game URL starts a new game. Transient game state is not stored in the URL.

---

## 6. Game Engine Interface

```rust
// Entry points
pub fn parse_config(game: &str, pairs: &[(String, String)])
    -> Result<GameConfig, ConfigError>;
pub fn subtypes(game: GameKind) -> &'static [SubtypeSpec];     // the registry
pub fn hint_for(subtype: SubtypeId) -> Option<&'static Hint>;
pub fn create_game(config: GameConfig, seed: u64)
    -> Result<Box<dyn Game>, ConfigError>;

impl GameConfig {
    pub fn validate(&self) -> Result<(), ConfigError>;          // incl. feasibility
    pub fn to_query_pairs(&self) -> Vec<(String, String)>;      // canonical (4.4)
}

pub trait Game {
    fn start(&mut self, now: Duration);
    fn tick(&mut self, now: Duration) -> GameState;
    fn current_question(&self) -> Option<&Question>;
    fn submit_answer(&mut self, raw: &str, now: Duration)
        -> Result<AnswerResult, GameError>;
    fn skip(&mut self, now: Duration) -> Result<SkipResult, GameError>;
    fn state(&self) -> GameState;
    fn is_finished(&self) -> bool;
}

pub enum AnswerResult {
    Correct   { first_try: bool },
    Incorrect { tries_left: TriesLeft },          // same question stays
    Exhausted { correct_answer: Answer },         // out of tries; advanced
}
pub struct SkipResult { pub correct_answer: Answer }   // advanced
pub enum TriesLeft { Limited(u32), Unlimited }
```

Key points:

- `now` is a monotonic duration supplied by the frontend, not wall-clock time. This keeps the engine deterministic and unit-testable.
- `create_game` validates the config (including feasibility) and **generates question 0 immediately**, so `current_question()` is available before `start`. Submissions before `start` fail with `GameNotStarted`.
- `submit_answer` owns parsing, validation, try-counting, scoring, counters, and progression (Section 12).
- `Question` carries structured prompt data, its `subtype`, and `answer_may_be_negative` (so the frontend can offer a ± button, Section 13.5). It never exposes the correct answer; that is revealed only through `Exhausted` and `SkipResult`.
- The frontend never manipulates game internals.

---

## 7. Game Engine Responsibilities

The game engine owns:

- configuration parsing, validation, feasibility checks, and canonical serialization
- the subtype registry and hint content
- question generation (deterministic, seeded)
- answer parsing and validation
- try counting, skipping, scoring, and progression
- game timing semantics and completion

The frontend owns:

- rendering (including the settings form, generated from the registry)
- user input and keyboard/touch interaction
- displaying timer, score, tries, feedback, and hints
- navigation and presets
- animations

The frontend **displays game state**; it does not define its semantics.

---

## 8. Randomness and Seeds

Generation is deterministic given:

```text
GameConfig + Seed
```

### 8.1 Per-question RNG (changed in v2)

Because a question can now receive several guesses, or be skipped, the sequence must not depend on how many submissions occurred. Therefore:

> Question *i* (0-based) is generated from an RNG derived purely from `(seed, i)`, e.g. `ChaCha8Rng::seed_from_u64(mix(seed, i))` with a fixed, documented, pure `mix` function.

`i` increments each time a question is **resolved** (answered correctly, tries exhausted, or skipped). The choice of subtype (uniform among enabled rows) and all values are drawn from this per-question RNG. The `mix` function and generation order are part of the seeded-URL contract: once released, changing them changes what an existing `seed=` URL produces.

Candidate tables built at `create_game` (Section 9.2) are deterministic functions of the config alone.

### 8.2 Seed origin (current: client-side)

1. The Leptos/Wasm app parses and validates `GameConfig` from the URL query.
2. It generates a random seed locally (e.g. `getrandom`, backed by `crypto.getRandomValues`), unless a `seed` parameter is present.
3. It calls `engine::create_game(config, seed)`.

The engine never generates its own seed. Refreshing repeats steps 1–3 with a new seed.

### 8.3 Seed origin (future: server-side)

If Axum is reintroduced (Section 3), the server generates the seed and delivers `GameConfig + Seed` to the client, which then calls `create_game(config, seed)` exactly as today. Everything downstream is identical.

### 8.4 Explicit seeds

An explicit `seed` query parameter enables reproducible games, challenges, shared sequences, debugging, and testing. When present it overrides generation. It does not appear in ordinary URLs or in the form.

---

## 9. Subtypes and Games

### 9.1 The subtype registry

Every subtype is described by static data in the engine:

```rust
pub struct SubtypeSpec {
    pub id: &'static str,                 // URL key: "add","sub","mul","div","len2","len3","pos"
    pub game: GameKind,
    pub label: &'static str,              // shown in the form
    pub inputs: &'static [VariableSpec],  // ordered input variables
    pub answer: Option<AnswerRangeSpec>,  // Some => ":out" is supported
    pub flags: &'static [FlagSpec],
    pub hint: Option<&'static Hint>,      // None for arithmetic in the MVP
}
pub struct VariableSpec    { pub key: &'static str, pub label: &'static str,
                             pub bounds: (i64, i64), pub default: (i64, i64) }
pub struct AnswerRangeSpec { pub label: &'static str,
                             pub bounds: (i64, i64), pub default: (i64, i64) }
pub struct FlagSpec        { pub key: &'static str, pub label: &'static str,
                             pub default: bool }
```

Each subtype also implements generation behind an internal trait (names indicative):

```rust
trait SubtypeImpl {
    fn spec(&self) -> &'static SubtypeSpec;
    fn prepare(&self, row: &RowConfig) -> Result<Prepared, ConfigError>; // feasibility + candidate table
    fn generate(&self, prepared: &Prepared, rng: &mut ChaCha8Rng) -> Generated; // question + answer
}
```

`prepare` runs once per enabled row inside `create_game` / `validate`. It returns `NoValidQuestions` if nothing can be generated. `generate` is pure given the RNG.

The parser, serializer, validator, and frontend form are all driven by the registry. They contain **no per-subtype code**.

### 9.2 Range targets and feasibility

For subtypes with an answer range, a row's `target` selects what its range(s) constrain:

| Target | Meaning |
|---|---|
| `Inputs` (`:in`, default) | the given numbers in the question (components, counts) |
| `Answer` (`:out`) | the value the player must enter |

Some range combinations admit no valid question (e.g. 3D integer lengths of 1–2). Candidate tables make this detectable, so `validate()` rejects such rows with `NoValidQuestions { subtype }`, which the form shows next to the offending row.

### 9.3 Arithmetic

Subtypes (in registry order). Ranges refer to **operands**, not results, except where noted.

| id | Label | Inputs (default range) | Flags | Notes |
|---|---|---|---|---|
| `add` | Addition | A 10–99, B 10–99 | — | `A + B` |
| `sub` | Subtraction | A 10–99, B 10–99 | `neg` ("allow negative results", off) | see below |
| `mul` | Multiplication | A 2–20, B 2–20 | — | `A × B` |
| `div` | Division | Divisor 2–12, Quotient 2–12 | — | see below |

Bounds: operands `0..=100_000` for `add`/`sub`/`mul`; `div` divisor `1..=10_000`, quotient `0..=10_000`. Arithmetic has **no answer range** (`:out` is unsupported) in the MVP.

Generation:

- Uniformly choose an enabled subtype, then draw each operand independently from its range.
- **Subtraction without `neg`**: the answer must be non-negative. To avoid rejection loops, draw `A` uniformly from `[max(minA, minB), maxA]`, then `B` uniformly from `[minB, min(maxB, A)]`. Feasibility requires `maxA >= minB` (else `NoValidQuestions`). With `neg` set, draw A and B independently and allow negative answers.
- **Division** is always exact. The row's two variables are the **divisor** and the **quotient**; the question is `(divisor × quotient) ÷ divisor` and the answer is the quotient. (The quotient range therefore doubles as the answer range, which is why no `:out` toggle is offered.)
- Examples: `347 + 821`, `17 × 82`, `144 ÷ 12`.

### 9.4 Bayes

One subtype in the MVP, but the architecture expects more (Section 9.6).

| id | Label | Inputs (default) | Answer range (default) |
|---|---|---|---|
| `pos` | Posterior after a positive test | True positives 1–50, False positives 1–50 (bounds 1–1000) | Percentage 10–90 (bounds 1–99) |

Scenario (natural frequencies): sick people who test positive (**TP**) and healthy people who test positive (**FP**) determine the answer. The answer is the integer percentage

```text
100 × TP / (TP + FP)
```

Only combinations where this is an **exact integer** are generated.

Distractor counts: false negatives `FN` and true negatives `TN` are generated so all counts are positive integers, with `sick = TP + FN`, `healthy = FP + TN`, `population = sick + healthy ≤ 10_000`. They never affect the answer (this is the point of the exercise; see the hint).

Prompt example: *"Of 1,000 people, 200 have a condition. 30 of the sick people test positive; 70 of the healthy people test positive. Of everyone who tests positive, what percentage have the condition?"* → answer `30`.

Range targets:

- **Inputs:** the range(s) constrain TP and FP. Candidates are all `(TP, FP)` pairs within range whose percentage is an exact integer. One range applies to both; two ranges apply to TP then FP.
- **Answer:** a single range constrains the percentage `p`. Candidates are `(p, k)` pairs where, with `g = gcd(p, 100)`, `TP = k·p/g` and `TP + FP = k·100/g`, restricted to `TP + FP ≤ 200`. Every `p` in `1..=99` has at least one candidate, so `:out` rows are always feasible within bounds.

Potential future subtypes (not MVP): multiple hypotheses, rates-based medical tests (prevalence/sensitivity/false-positive rate), sequential updating, odds form, likelihood ratios.

### 9.5 Linear Algebra

| id | Label | Inputs (default) | Answer range (default) |
|---|---|---|---|
| `len2` | Vector length, 2D | Component magnitude 1–20 (bounds 1–100) | Length 5–50 (bounds 1–200) |
| `len3` | Vector length, 3D | Component magnitude 1–20 (bounds 1–100) | Length 3–30 (bounds 1–200) |

The question is *"v = (3, 4), ‖v‖ = ?"*; the answer is an exact positive integer norm (so no decimal tolerance), and the answer input still accepts decimal-equivalent text (`5` or `5.0`).

Candidate generation: enumerate all sorted integer tuples with every component ≥ 1 whose squared sum is a perfect square.

- **Inputs:** keep tuples with every component within the range (the range applies to each component's absolute value).
- **Answer:** keep tuples whose norm is within the range.

At generation time, pick a candidate uniformly, permute its components randomly, and negate each component with probability ½.

Enumeration cost is bounded by the registry bounds (≈1.7×10⁵ triples for 3D components ≤ 100; ≈1.3×10⁶ for 3D norm ≤ 200), which is cheap in Wasm.

Potential future subtypes (not MVP): dot product, vector addition, 2×2 determinant, matrix–vector product.

### 9.6 Adding a subtype later

Adding a subtype (e.g. `dot2`, `det2`, `bayes_odds`) requires **only engine changes**:

1. Add its `SubtypeSpec` (variables, bounds, defaults, flags, answer-range support, hint) to the game's registry list.
2. Implement `SubtypeImpl::prepare` / `generate`.
3. Add a `PromptData` variant if the prompt shape is new, and an `Answer` variant if the answer type is new (Section 10).
4. Add unit tests (Section 16).

The URL parser, serializer, validator, settings form, play screen, and hint panel need no changes, except that the frontend must know how to render a new `PromptData` variant.

### 9.7 Hints

Subtypes with a `hint` get a hint button on the play screen (Section 13.4). Hints are structured static data owned by the engine, so they are testable and travel with the subtype:

```rust
pub struct Hint {
    pub title: &'static str,
    pub steps: &'static [&'static str],
    pub example: HintExample,
}
pub struct HintExample {
    pub problem: &'static str,
    pub working: &'static [&'static str],
    pub answer: &'static str,
}
```

Arithmetic subtypes have `hint: None` in the MVP; the field exists so hints can be added later without structural change.

Initial hint content (wording may be polished, structure is fixed):

**`len2` — Length of a 2D vector**

1. Square each component.
2. Add the squares together.
3. Take the square root of the sum. That is the length.

*Example:* v = (3, 4) → 3² = 9, 4² = 16 → 9 + 16 = 25 → √25 = **5**.

**`len3` — Length of a 3D vector**

1. Square each of the three components.
2. Add the three squares together.
3. Take the square root of the sum. That is the length.

*Example:* v = (1, 2, 2) → 1 + 4 + 4 = 9 → √9 = **3**.

**`pos` — Chance of the condition after a positive test**

1. Ignore everyone who tested negative. Only people who tested positive matter.
2. Count all the positives: true positives (sick, tested positive) plus false positives (healthy, tested positive).
3. Divide the true positives by all the positives, then multiply by 100 to get a percentage.

*Example:* 10 sick people and 10 healthy people test positive → 10 + 10 = 20 positives → 10 ÷ 20 = 0.5 → **50%**.

---

## 10. Common Answer Model

The engine does not assume every answer is an integer.

```text
Answer
├── Integer(i64)
├── Decimal(fixed-point mantissa + scale; no f64)
└── future answer types
```

- Comparison is exact and normalized (`5` equals `5.0`).
- The MVP frontend exposes all exercises through a simple text input.
- `Question` carries `answer_may_be_negative: bool` (true only for subtraction with `neg`; vector lengths are never negative).

---

## 11. Timing

Game duration is part of `GameConfig` (`duration=60`).

- The game starts explicitly.
- The engine owns timing semantics: monotonic `now` values supplied by the frontend.
- No pause functionality; elapsed time continues if the tab is backgrounded.
- The game ends at its defined end time.
- Guesses and skips after the end time are rejected (`SubmittedAfterEndTime`).
- The frontend displays remaining time.
- Opening a hint does **not** affect the timer.

---

## 12. Tries, Skipping, and Scoring

### 12.1 Tries

`tries` is the number of guesses allowed **per question**, counting the first guess. Default `1` (identical to v1 behaviour). `0` is unlimited.

`submit_answer` behaviour:

| Situation | Result | Effect on question |
|---|---|---|
| Unparseable input | `Err(InvalidAnswerFormat)` | none; **does not consume a try** |
| Correct | `Correct { first_try }` | resolved, advance |
| Wrong, tries remain | `Incorrect { tries_left }` | **same question stays** |
| Wrong, last try used | `Exhausted { correct_answer }` | resolved as incorrect, advance |

With `tries = 1`, any wrong answer is immediately `Exhausted`, which lets the UI show the correct answer. With `Unlimited`, `Exhausted` never occurs.

### 12.2 Skip

`skip(now)` resolves the current question as incorrect (and as skipped), returns the correct answer, and advances. It is always available, which is essential with unlimited tries (otherwise a player could be stuck on one question until time ends).

### 12.3 Scoring and counters

```text
correct answer, on any try -> score +1
exhausted / skipped        -> score +0
```

The engine keeps:

```text
score
questions_attempted   = questions_correct + questions_incorrect   (resolved questions)
questions_correct
questions_incorrect   (includes skipped)
questions_skipped
first_try_correct
total_guesses         (valid submissions, including retries)
elapsed_time
```

A question still in progress when time runs out is not counted as attempted; its valid guesses still count toward `total_guesses`. Speed bonuses and streaks are not part of the MVP.

---

## 13. Frontend

Use **Leptos + Wasm** with a deliberately minimalist, mobile-first, single-column UI.

### 13.1 Routes and screens

| Route | Screen |
|---|---|
| `/` | Home: choose a game (links to its settings screen) |
| `/configure/:game` | Settings form (13.2). Accepts the same query string as `/play`, to prefill |
| `/play/:game?...` | Start screen → play screen → results screen |

If a `/play` URL has a configuration error, show a readable message and links to the settings screen and home. If a `/configure` URL has a configuration error, show the message as a banner and fall back to the default form.

### 13.2 Settings screen

The form is **generated from the subtype registry** (no per-game form code). One card per subtype row:

```text
Arithmetic — Settings

Duration (s) [ 60 ]      Tries per question [ 1 ]   (0 = unlimited)

[x] Addition        A [10]–[99]    B [10]–[99]
[ ] Subtraction     A [10]–[99]    B [10]–[99]    [ ] allow negative results
[x] Multiplication  A [2]–[20]     B [2]–[20]
[ ] Division        Divisor [2]–[12]   Quotient [2]–[12]

Presets: [Easy] [Hard]
[ Start ]   [ Copy link ]
```

```text
Linear Algebra — Settings

[x] 2D length   Range applies to: (•) Components ( ) Answer   [1]–[20]
[ ] 3D length   Range applies to: (•) Components ( ) Answer   [1]–[20]
```

```text
Bayes — Settings

[x] Posterior after a positive test
    Range applies to: (•) Inputs ( ) Answer
    True positives [1]–[50]    False positives [1]–[50]
```

Behaviour:

- Ticking a row enables it and fills its default ranges from the registry; unticking disables its inputs. Switching the range target swaps the inputs between the subtype's input variables and its single answer range.
- The target toggle appears only for subtypes whose registry entry has an answer range.
- Form state holds **text** (so partial typing works). On every change it is converted to a `GameConfig`, checked with `validate()`, and errors are shown inline next to the row named by the error's `field` or `subtype` (including `NoValidQuestions`). **Start** is disabled while invalid or while no row is ticked.
- **Start** navigates to `/play/:game?<to_query_pairs()>`. **Copy link** copies the absolute play URL via the Clipboard API, falling back to a visible read-only text field.
- Presets (4.6) replace the form state.
- Each row is a card that wraps on narrow screens; number inputs use `inputmode="numeric"`.

### 13.3 Play screen

```text
+------------------------------------------+
| Linear Algebra                     00:47 |
|                                          |
|               v = (3, 4)                 |
|               ||v|| = ?                  |
|                                     [ ? ]|
|          [__________]   [ Skip ]         |
|                                          |
|           Tries left: 2                  |
|           ✗ Incorrect — try again        |
|                  17 / 20                 |
+------------------------------------------+
```

Mobile uses the same elements in one column.

- Explicit **Start** screen first, showing a config summary: enabled rows with their ranges and targets, tries, and duration.
- On start: capture the monotonic clock, call `start(now)`, run a ~100 ms tick interval, focus the answer input.
- **Enter** submits. **Skip** is a large, always-visible button.
- The `?` hint button is shown only if the current question's subtype has a hint.
- **Tries indicator** (`Tries left: n`; for unlimited, `Tries: unlimited`) is shown when tries ≠ 1.
- **Feedback** (text/icon plus color, `aria-live`):
  - correct: `✓ Correct`
  - wrong with tries left: `✗ Incorrect — n tries left`; the question stays, input is cleared and refocused
  - exhausted or skipped: `✗ Answer was 5` (or `Skipped — answer was 5`), shown briefly while the next question appears
- The counter shows `correct / attempted`.
- When the game finishes, show the **results screen**: score, questions attempted, correct, incorrect (of which skipped), first-try-correct and first-try accuracy, total guesses, duration, **Play again** (same config, fresh seed), **Change settings** (links to `/configure/:game` with the same query), and a shareable configuration URL.

### 13.4 Hint panel

- A `?` button (`aria-expanded`, `aria-controls`) **toggles** the hint on click or tap. **There is no hover behaviour**, consistent with Section 14.
- The panel is rendered **inline between the question and the input**, not as a modal or overlay, so the input stays visible above the mobile keypad. It scrolls internally if tall.
- Content comes from the engine's `Hint` for the current question's subtype: title, numbered steps, then the worked example.
- The panel **closes automatically when the next question appears** (the subtype may change).
- Opening or closing the hint never pauses the timer, never affects scoring, and is not counted.
- After closing, focus returns to the answer input.

### 13.5 Numeric input handling

The answer field accepts plain, locale-independent numeric text.

Accepted characters:

- digits `0-9`
- a single leading `-` for negative numbers
- a single `.` as the decimal separator

Not supported: `,` as decimal or grouping separator, scientific notation, whitespace, other formatting.

Rules:

- **Leading zeros are accepted** (`007`).
- A lone `-` or `.` is an incomplete entry; submission is blocked until a digit is present.
- Keystroke filtering is a UX convenience; the **authoritative parse happens once, in the engine**, at submission.
- Mobile `inputmode`: `numeric` for Arithmetic and Bayes, `decimal` for Linear Algebra.
- **Negative answers on mobile:** iOS numeric and decimal keypads have no minus key. When the current question has `answer_may_be_negative`, the frontend shows a **± button** beside the input that toggles the leading `-` (typing `-` on a physical keyboard still works).

---

## 14. Mobile and Desktop

Both are first-class targets. Requirements:

- keyboard-friendly on desktop
- touch-friendly on mobile, large touch targets (including Skip, ?, ±)
- automatic input focus
- appropriate mobile input types
- Enter submits an answer
- **no dependency on hover** (hints, tooltips, and every control work by tap/click/keyboard)
- portrait mode works well
- minimal visual clutter

The interface is designed as a responsive single-column experience rather than a desktop UI adapted to mobile. The settings form's row cards wrap on narrow screens.

---

## 15. Engine/Frontend Boundary

The engine stays behind the interface in Section 6 rather than being written against Leptos types. This is plain separation of concerns: the engine is unit-testable without a browser, and Leptos reactivity stays out of generation, scoring, and validation (Section 22 records why a second frontend is not a goal).

---

## 16. Testing

The engine must be testable without a browser or web server. Native tests cover:

### Configuration

- valid configs; invalid ranges; wrong range counts; out-of-bounds values
- single range applied to all inputs
- `:out` on a subtype without an answer range
- invalid `tries` (`-1`, `101`, non-numeric); `tries=0` ⇒ `Unlimited`
- invalid duration; duplicate keys; unknown keys ignored
- orphan flag (`sub_neg=1` without `sub`)
- no rows enabled
- **feasibility**: `len3=1-2`, `sub=1-5,10-20` without `neg`, etc. ⇒ `NoValidQuestions`
- **round-trip**: `parse(serialize(c)) == c` and `serialize(parse(q))` is canonical

### Registry

- every subtype's default ranges are within its bounds and feasible
- every subtype listed in the form has a unique `id`; flag keys unique per subtype
- every non-arithmetic subtype has a hint with ≥ 1 step and a non-empty example

### Question generation

- generated values respect configured ranges, **for both targets** (components within range for `:in`; norm/percentage within range for `:out`)
- subtraction without `neg` never yields negatives; with `neg` can
- division is always exact
- Bayes percentage is always an exact integer; distractor counts are positive and consistent
- Linear Algebra norms are exact integers; components within range by absolute value
- seeded generation is reproducible
- **question *i* is identical regardless of how many wrong guesses or skips preceded it** (per-question RNG, Section 8.1)

### Tries and skipping

- `tries=1`: wrong ⇒ `Exhausted` with correct answer
- `tries=3`: wrong, wrong ⇒ `Incorrect` with 2 then 1 left; third wrong ⇒ `Exhausted`
- correct on 2nd try ⇒ `Correct { first_try: false }`, score +1, `first_try_correct` unchanged
- `Unlimited`: never exhausts; `Skip` always works
- unparseable input does not consume a try
- skip counts as incorrect and skipped; returns the correct answer

### Answer validation, scoring, timing

- correct accepted, incorrect rejected, edge cases (`5` vs `5.0`, leading zeros, negatives)
- counters add up: `attempted = correct + incorrect`
- fake `Duration` values verify start, tick, finish, `GameNotStarted`, `SubmittedAfterEndTime`, `GameAlreadyFinished`

Arithmetic, Bayes, and Linear Algebra each have independent tests. UI tests (and Axum tests, if ever adopted) are separate.

---

## 17. Accessibility

The MVP uses:

- semantic HTML (`main`, `header`, `form`, `label`, `button`, `fieldset`/`legend` for each settings row)
- visible focus states and full keyboard operation
- appropriate labels (every range input names its variable: "Addition, operand A, minimum")
- hint button with `aria-expanded` / `aria-controls`; the panel is a labelled region
- `aria-live` regions for the timer, feedback, and tries-left
- sufficient contrast
- state communication that does not rely solely on color (✓ / ✗ text)
- the ± button has an accessible name ("Toggle negative sign")

---

## 18. Explicitly Out of Scope

Do not implement these in the MVP:

- user accounts, authentication, database, persistent game history
- leaderboards, multiplayer, WebSockets, Redis
- server-side game sessions
- pause/resume
- sophisticated scoring (speed bonuses, streaks, hint penalties)
- **generic difficulty levels** (presets are just prefilled settings)
- **remembering settings** between visits (e.g. `localStorage`)
- **counting or reporting hint usage**
- weighted subtype selection (selection is uniform among enabled rows)
- per-subtype statistics on the results screen
- `:out` targeting for Arithmetic
- complex linear-algebra input (matrix/vector entry)
- complex Bayes exercises beyond the `pos` subtype
- analytics infrastructure, admin interface

---

## 19. Initial Project Shape

A Cargo workspace with the engine as its own crate so it can compile natively and to `wasm32`:

```text
mindgym/
├── Cargo.toml                 # workspace: engine + frontend
├── engine/                    # no leptos / wasm / web deps
│   ├── Cargo.toml
│   └── src/
│       ├── lib.rs
│       ├── core.rs            # Game trait, GameState, Question, AnswerResult, SkipResult
│       ├── config.rs          # GameConfig, RowConfig, Tries, parse_config, to_query_pairs
│       ├── registry.rs        # SubtypeSpec & friends, subtypes(), SubtypeImpl trait
│       ├── hints.rs           # Hint data, hint_for()
│       ├── errors.rs          # ConfigError, GameError, RangeErrorReason
│       ├── answer.rs          # Answer parsing and exact comparison
│       ├── rng.rs             # per-question RNG derivation (mix function)
│       ├── arithmetic.rs      # add/sub/mul/div
│       ├── bayes.rs           # pos
│       └── linear_algebra.rs  # len2/len3
├── frontend/                  # Leptos CSR
│   ├── Cargo.toml
│   ├── Trunk.toml
│   ├── index.html
│   ├── style.css
│   └── src/
│       ├── main.rs
│       ├── app.rs             # router: /, /configure/:game, /play/:game
│       ├── clock.rs           # monotonic performance.now() wrapper
│       ├── seed.rs            # explicit seed or browser randomness
│       ├── presets.rs         # preset query strings (Section 4.6)
│       └── components/
│           ├── home.rs
│           ├── settings_form.rs   # generated from the registry
│           ├── row_editor.rs      # one subtype row
│           ├── start_screen.rs
│           ├── play_screen.rs
│           ├── hint_panel.rs
│           └── results.rs
├── server/                    # NOT created for the MVP (Section 3); reserved slot
├── .gitignore                 # target/, frontend/dist/
└── README.md
```

---

## 20. MVP Success Criteria

The MVP is successful when a user can:

1. Open the site and choose a game.
2. Tick the subtypes they want and set each one's ranges (and, for Bayes and Linear Algebra, whether the range applies to inputs or the answer), the duration, and tries per question.
3. Start the game and play for the configured time.
4. Enter answers rapidly using desktop or mobile input, retry within the tries limit, or skip.
5. Open a hint for a Bayes or Linear Algebra question and read the method plus a simple example.
6. Receive immediate correct/incorrect feedback and see score and remaining time.
7. Finish the game and see the result.
8. Share a human-readable URL representing the same configuration.

Technically, the MVP should demonstrate that:

- the engine is independent of the frontend and independently testable;
- no database or user accounts are required;
- configurations (including per-subtype rows) are represented cleanly as URLs and round-trip exactly;
- deterministic generation works, including across retries and skips;
- new subtypes can be added by changing only the engine (Section 9.6).

---

## 21. Error Types

The engine (and the server, if ever adopted) share two small error enums so validation lives in one place and the frontend has a stable, typed contract.

### 21.1 Configuration errors

Raised while parsing or validating a `GameConfig`, before any game exists.

```rust
enum ConfigError {
    UnknownGameType(String),
    InvalidRange { field: String, reason: RangeErrorReason }, // field: "add" or "add.b"
    InvalidDuration(String),
    InvalidTries(String),
    InvalidSeed(String),
    DuplicateParameter(String),
    InvalidTarget { subtype: String, value: String },        // not "in" / "out"
    UnsupportedRangeTarget { subtype: String },              // ":out" without an answer range
    InvalidFlag { key: String },                             // flag without its row
    MissingRequiredField(String),
    NoSubtypesEnabled,
    NoValidQuestions { subtype: String },                    // feasibility failure
}

enum RangeErrorReason {
    MinGreaterThanMax,
    NotANumber,
    OutOfBounds,
    WrongRangeCount { expected: usize, found: usize },
}
```

### 21.2 Game errors

Raised once a game exists.

```rust
enum GameError {
    GameNotStarted,
    GameAlreadyFinished,
    SubmittedAfterEndTime,       // applies to submit_answer and skip
    InvalidAnswerFormat(String), // does not consume a try
    NoCurrentQuestion,           // defensive
}
```

### 21.3 Design notes

- Both enums derive via `thiserror` so messages are not duplicated across layers.
- `ConfigError` (can a game be *created*?) and `GameError` (what went wrong *during* play?) stay separate; signatures make this visible.
- Per-game modules do not define their own error types; game-specific failures are variants of these two.
- The `field`/`subtype` strings in `ConfigError` use registry ids so the settings form can attach messages to the right row.
- The enums are expected to grow with new games and subtypes.

---

## 22. Design Alternatives Considered

### 22.1 Server-side game engine (rejected)

A backend hosting the running engine would require server-side sessions, contradicting Section 18, and would add latency to every round-trip with no benefit: nothing in the MVP needs a trusted server authority over game state.

### 22.2 Dual Leptos/TypeScript frontend via a Wasm-exposed engine (rejected)

A `wasm-bindgen` bridge crate would have let a TypeScript frontend share the engine. It was rejected once the TypeScript comparison was dropped as a goal: the bridge would add a serialization boundary and API constraints for a need that no longer exists. The underlying idea (one engine, no per-frontend reimplementation) survives as the single `engine` crate.

### 22.3 Axum backend for the MVP (deferred, not rejected)

Once server-side rendering of game state was ruled out and no MVP feature needed a trusted server, Axum's remaining job (static serving and a config check the client can do itself) did not justify running a backend. It is **deferred** rather than rejected because shortlinks, trusted seeds, or other features may later need it (Section 3).

### 22.4 Fixed difficulty bundles (replaced in v2)

v1's design used a few predefined configurations (an "easy" and a "hard" link per game). These were replaced by per-subtype rows because the player can then tune exactly the skill they want to practise. Presets remain, but only as prefilled form values (Section 4.6).

### 22.5 Per-game typed config structs (replaced in v2)

v1 sketched `ArithmeticConfig` with one `Option<OperandRange>` per operation. This would have required separate parsing, serialization, and form code for every game. v2 uses a single generic `GameConfig` of rows interpreted through the subtype registry (Sections 4.1, 9.1).

### 22.6 Hover-triggered hints (rejected)

Showing hints on mouse hover was considered and rejected: hover does not exist on touch devices and Section 14 forbids hover dependency. Hints toggle on click/tap/keyboard only.

### 22.7 Advance-on-every-submission (replaced in v2)

v1 advanced to the next question on every submission and derived the sequence from `Seed + submission count`. With configurable tries, a submission may leave the question unchanged, so the sequence is now derived from `Seed + question index` (Section 8.1).

---

## 23. Technology and Build Decisions

- **Static CSR only**: no `server/` crate, backend, DB, or sessions.
- **Frontend**: Leptos **0.8.x** (CSR) with `leptos_router 0.8`, built with **Trunk 0.22.x**. (Use the latest stable 0.8 release; pre-release 0.9 candidates are not used.)
- **Engine dependencies**: `thiserror`, `rand` + `rand_chacha` (seeded PRNG, wasm-compatible), no web dependencies.
- **Frontend dependencies**: `leptos`, `leptos_router`, `web-sys` (Window, Performance, Clipboard, Location features as needed), `wasm-bindgen`, `getrandom` (with the browser-randomness feature matching the chosen version), `console_error_panic_hook`.
- **Config parsing**: the frontend decodes the URL; the engine validates parsed `(key, value)` pairs, never a URL string.
- **Deployment**: static hosts must serve `index.html` for `/play/...` and `/configure/...` deep links (e.g. a `404.html` fallback on GitHub Pages, or a host rewrite). The deployment host is still to be confirmed.

Verification:

```bash
cargo fmt --all -- --check
cargo clippy -p engine --all-targets -- -D warnings
cargo test -p engine
cargo check -p frontend --target wasm32-unknown-unknown
cd frontend && trunk build --release
```

Manual checks: all three games start and finish; each subtype appears when enabled and never when disabled; ranges respected for both targets; tries 1, 3, and 0 behave per Section 12; Skip works; hints open and close by tap and keyboard and do not affect the timer; negative answers can be entered on a phone via ±; the same `seed` URL reproduces the same sequence even with different wrong-guess/skip behaviour; layout works on desktop and narrow mobile widths; keyboard-only play works.
