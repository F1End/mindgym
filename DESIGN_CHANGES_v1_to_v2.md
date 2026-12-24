# Changes: MVP v1 → v2

**Audience:** the agent updating the existing code (built from `MVP_design_1.txt` and `IMPLEMENTATION_PLAN.md`).
**Reference:** `MVP_design_2.md` is the full target design; section numbers below refer to it. Where this file and the design disagree, the design wins.
**Note:** type and file names below follow the original plan. If the existing code uses different names, map them accordingly, but keep the behaviours.

---

## 1. Summary of the four features

1. **Settings rows per subtype** replace hard-coded difficulty bundles. Each subtype (add, sub, mul, div, len2, len3, pos) has a checkbox and one range input per variable. Enabled subtypes are the ones present in the config.
2. **Range target** (`in` / `out`) for Bayes and Linear Algebra: the range constrains either the question's input numbers or the answer.
3. **Tries per question** (`tries=N`, default 1, `0` = unlimited) plus an always-available **Skip**.
4. **Hints**: a `?` button (click/tap only, no hover) that toggles an inline panel with a method and a very easy worked example, for Bayes and Linear Algebra subtypes.

Also new: Subtraction and Division subtypes in Arithmetic; a ± button for negative answers on mobile; a settings screen at `/configure/:game`.

---

## 2. Breaking changes

| Area                               | v1                                                    | v2                                                                                        |
| ---------------------------------- | ----------------------------------------------------- | ----------------------------------------------------------------------------------------- |
| URL for arithmetic                 | `add=99-999` (one range for both operands)            | still valid (single range applies to both operands); explicit form is `add=99-999,99-999` |
| URL for linear algebra             | `dimension=2`                                         | **removed**; use `len2=<range>` / `len3=<range>`                                          |
| URL for Bayes                      | `bayes?duration=60` (no rows)                         | **now requires a row**: `pos=1-50,1-50` (no rows ⇒ `NoSubtypesEnabled`)                   |
| Config types                       | `ArithmeticConfig` with `Option<OperandRange>` per op | generic `GameConfig { game, duration, tries, rows }`                                      |
| Progression                        | every successful submission advances                  | a wrong answer with tries left **keeps the same question**                                |
| Question RNG                       | sequence depends on seed + submission count           | question *i* depends only on seed + `i`                                                   |
| Counters                           | attempted / correct / incorrect per submission        | per **resolved question**, plus skipped, first-try-correct, total-guesses                 |
| `ConfigError::NoOperationsEnabled` | arithmetic-specific                                   | renamed `NoSubtypesEnabled` (all games)                                                   |

Seeded URLs produced by v1 will **not** reproduce the same sequences in v2 (per-question RNG). This is expected.

---

## 3. Engine changes (`engine/`)

### 3.1 New files

- `registry.rs`: `SubtypeSpec`, `VariableSpec`, `AnswerRangeSpec`, `FlagSpec`, `SubtypeId`, `subtypes(game)`, internal `SubtypeImpl` trait (Design 9.1).
- `hints.rs`: `Hint`, `HintExample`, `hint_for(subtype)`, and the three hint texts (Design 9.7).
- `rng.rs`: `question_rng(seed, index) -> ChaCha8Rng` using a fixed, pure mixing function (e.g. splitmix64 of `seed ^ index * GOLDEN_RATIO_64`). Document it; changing it later breaks seeded URLs.

### 3.2 `config.rs` (rewrite)

Replace per-game config structs with:

```rust
pub struct GameConfig { pub game: GameKind, pub duration: Duration,
                        pub tries: Tries, pub rows: Vec<RowConfig> }
pub enum Tries { Limited(u32), Unlimited }          // Limited: 1..=100
pub struct RowConfig { pub subtype: SubtypeId, pub target: RangeTarget,
                       pub ranges: Vec<Range>, pub flags: BTreeSet<String> }
pub enum RangeTarget { Inputs, Answer }
pub struct Range { pub min: i64, pub max: i64 }
```

Parsing (`parse_config(game, pairs)`), driven entirely by the registry (Design 4.2):

- Row param: `<id>=<range>[,<range>][:in|:out]`. Presence enables the row.
- One range applies to all input variables; otherwise the count must equal the number of input variables (`WrongRangeCount`). `:out` needs exactly one range.
- `:out` on a subtype with no answer range ⇒ `UnsupportedRangeTarget`.
- Flags: `<id>_<flag>=1` (e.g. `sub_neg=1`); recognized flag with no row ⇒ `InvalidFlag`.
- `tries`: integer `0..=100`; `0` ⇒ `Unlimited`; default `1`. Otherwise `InvalidTries`.
- `duration` unchanged (default 60, `5..=600`). `seed` unchanged.
- Duplicate keys ⇒ `DuplicateParameter`. Unknown keys ignored. No rows ⇒ `NoSubtypesEnabled`.
- Per-variable bounds come from the registry; violations ⇒ `InvalidRange { field: "add" | "add.b", reason }`.

Add:

```rust
impl GameConfig {
    pub fn validate(&self) -> Result<(), ConfigError>;   // bounds + feasibility (calls prepare per row)
    pub fn to_query_pairs(&self) -> Vec<(String, String)>; // canonical form, Design 4.4
}
```

Canonical serialization: rows in registry order, then flags, then `tries`, then `duration`; collapse equal input ranges to one range; omit `:in`; always write `tries` and `duration`. `parse(serialize(c)) == c` must hold.

### 3.3 Registry contents

Define these specs exactly (id, inputs with `bounds` / `default`, answer range, flags). Full definitions in Design 9.3–9.5.

| id     | Inputs (bounds → default)                       | Answer range | Flags               |
| ------ | ----------------------------------------------- | ------------ | ------------------- |
| `add`  | A, B: 0–100000 → 10–99                          | —            | —                   |
| `sub`  | A, B: 0–100000 → 10–99                          | —            | `neg` (default off) |
| `mul`  | A, B: 0–100000 → 2–20                           | —            | —                   |
| `div`  | Divisor 1–10000 → 2–12; Quotient 0–10000 → 2–12 | —            | —                   |
| `len2` | Component 1–100 → 1–20                          | 1–200 → 5–50 | —                   |
| `len3` | Component 1–100 → 1–20                          | 1–200 → 3–30 | —                   |
| `pos`  | TP 1–1000 → 1–50; FP 1–1000 → 1–50              | 1–99 → 10–90 | —                   |

### 3.4 `arithmetic.rs`

- Implement `add`, `sub`, `mul`, `div` as `SubtypeImpl`s. Uniform choice among enabled rows, using the per-question RNG.
- **sub without `neg`**: draw `A` uniformly from `[max(minA,minB), maxA]`, then `B` uniformly from `[minB, min(maxB, A)]`. Feasibility: `maxA >= minB`, else `NoValidQuestions`. With `neg`, draw independently; negative answers allowed.
- **div**: variables are divisor and quotient; question is `(divisor × quotient) ÷ divisor`; answer is the quotient. Always exact.
- Remove the old `subtraction`/`division` placeholder `Option` fields.

### 3.5 `bayes.rs`

- Single subtype `pos`. Answer = `100·TP/(TP+FP)` as an exact integer.
- **Inputs target**: candidate table of all `(TP, FP)` in range where `(100·TP) % (TP+FP) == 0`.
- **Answer target**: candidates `(p, k)` for `p` in range, `g = gcd(p,100)`, `TP = k·p/g`, `TP+FP = k·100/g`, with `TP+FP ≤ 200`.
- Generate distractors `FN`, `TN` (positive, never affect the answer) with `population = TP+FN+FP+TN ≤ 10_000`.
- Prompt wording: *"Of {N} people, {S} have a condition. {TP} of the sick people test positive; {FP} of the healthy people test positive. Of everyone who tests positive, what percentage have the condition?"*
- Empty candidate table ⇒ `NoValidQuestions { subtype: "pos" }`.

### 3.6 `linear_algebra.rs`

- Replace the `dimension` setting with subtypes `len2` and `len3`.
- Build a candidate table of sorted integer tuples (all components ≥ 1, squared sum a perfect square):
  - **Inputs**: every component within the range.
  - **Answer**: norm within the range.
- At generation: pick a candidate uniformly, shuffle components, negate each with probability ½. Answer is the positive integer norm.
- Empty table ⇒ `NoValidQuestions`.

### 3.7 `core.rs` and the `Game` trait

Add to the trait:

```rust
fn skip(&mut self, now: Duration) -> Result<SkipResult, GameError>;
```

Change results:

```rust
pub enum AnswerResult {
    Correct   { first_try: bool },
    Incorrect { tries_left: TriesLeft },     // question unchanged
    Exhausted { correct_answer: Answer },    // resolved incorrect, advanced
}
pub struct SkipResult { pub correct_answer: Answer }
pub enum TriesLeft { Limited(u32), Unlimited }
```

`Question` gains `subtype: SubtypeId` and `answer_may_be_negative: bool` (true only for `sub` with `neg`). The correct answer stays private inside the engine.

`submit_answer` logic (Design 12.1):

1. Reject if not started, finished, or after end time.
2. Parse; on failure return `InvalidAnswerFormat` **without** consuming a try or changing state.
3. Count a guess (`total_guesses += 1`).
4. Correct ⇒ `score += 1`, `questions_correct += 1`, `first_try_correct += 1` if no earlier wrong guess on this question, resolve, advance.
5. Wrong with tries left ⇒ decrement tries, return `Incorrect`; question stays.
6. Wrong on last try ⇒ `questions_incorrect += 1`, resolve, advance, return `Exhausted`. With `tries = 1` this is every wrong answer.
7. `Unlimited` never reaches step 6.

`skip`: same time and state checks; `questions_incorrect += 1`, `questions_skipped += 1`, resolve, advance, return the correct answer.

"Advance" = increment the question index and generate that question from `question_rng(seed, index)`; reset the tries counter. Question 0 is generated in `create_game` (so `current_question()` works before `start`; `submit_answer` before `start` ⇒ `GameNotStarted`).

`GameState` additions/changes:

```text
status, score, tries_left (for the current question),
questions_attempted (= correct + incorrect), questions_correct,
questions_incorrect (includes skipped), questions_skipped,
first_try_correct, total_guesses, elapsed / remaining
```

A question in progress at game end is not counted as attempted; its guesses remain in `total_guesses`.

### 3.8 `errors.rs`

- Rename `NoOperationsEnabled` → `NoSubtypesEnabled`.
- Add to `ConfigError`: `InvalidTries(String)`, `InvalidSeed(String)` (if absent), `DuplicateParameter(String)`, `InvalidTarget { subtype, value }`, `UnsupportedRangeTarget { subtype }`, `InvalidFlag { key }`, `NoValidQuestions { subtype }`.
- Add to `RangeErrorReason`: `WrongRangeCount { expected: usize, found: usize }`.
- Add to `GameError`: `GameNotStarted`. `SubmittedAfterEndTime` now also applies to `skip`.
- `field` strings in errors use registry ids (`"add"`, `"add.b"`) so the form can map errors to rows.

### 3.9 `lib.rs` public surface

Export: `parse_config`, `subtypes`, `hint_for`, `create_game`, `GameConfig` (with `validate`, `to_query_pairs`), registry types, `Hint`/`HintExample`, `Tries`, `TriesLeft`, the new result types, and the error enums.

---

## 4. Frontend changes (`frontend/`)

### 4.1 Routing (`app.rs`)

- Add `/configure/:game` (settings form). It accepts the same query string as `/play` to prefill. On config error: show a banner and use the default form.
- `/` becomes a game picker linking to `/configure/:game`.
- `/play/:game` keeps its behaviour: config error ⇒ readable message plus links to `/configure/:game` and home. A legacy URL such as `bayes?duration=60` or `linear-algebra?dimension=2` will show `NoSubtypesEnabled`; make that message helpful ("Choose at least one exercise type").

### 4.2 Settings form (new: `settings_form.rs`, `row_editor.rs`, `presets.rs`)

- Generate the form from `engine::subtypes(game)`; **no per-game form code**.
- Per row: checkbox + label; one number-input pair (min / max) per input variable with a label; a flag checkbox per `FlagSpec`; for subtypes with an answer range, an "applies to: inputs / answer" toggle. Switching the toggle swaps the row between the input variables and the single answer range.
- Ticking a row fills registry defaults; unticking disables its inputs.
- Hold text state for ranges; on each change build a `GameConfig`, call `validate()`, and show errors beside the row identified by the error's `field`/`subtype` (including `NoValidQuestions`). Disable **Start** while invalid or no row is ticked.
- Global inputs: **Duration** and **Tries per question** (helper text: "0 = unlimited").
- **Start** navigates to `/play/:game?` + `to_query_pairs()`. **Copy link** uses the Clipboard API with a read-only text fallback.
- Presets (chips) replace the form state: see Design 4.6 for the list. They are frontend data, not engine.
- Rows are cards that wrap on narrow screens.

### 4.3 Play screen (`play_screen.rs`, `start_screen.rs`)

- Start screen summary lists enabled rows with their ranges/targets, tries, duration.
- Add a **Skip** button (always visible, large touch target) calling `skip(now)`.
- Handle the three `AnswerResult`s:
  - `Correct`: `✓ Correct`, clear input, show next question.
  - `Incorrect { tries_left }`: show `✗ Incorrect — n tries left` (or "try again" if unlimited), **keep the question**, clear and refocus input.
  - `Exhausted { correct_answer }` / skip: briefly show `✗ Answer was X` (or "Skipped — answer was X"), then the next question.
- Show a tries indicator when `tries ≠ 1` (`Tries left: n` or `Tries: unlimited`), in an `aria-live` region.
- Counter shows `correct / attempted`.
- Show a **± button** next to the input when `question.answer_may_be_negative`; it toggles a leading `-`. Keep typing `-` working.
- Rendering of `PromptData` for the new subtypes: subtraction `A − B`, division `D ÷ d`, 2D/3D vectors `v = (…)`.

### 4.4 Hint panel (new: `hint_panel.rs`)

- Render a `?` button only if `hint_for(question.subtype)` is `Some`.
- Button toggles an inline panel (`aria-expanded`, `aria-controls`) placed **between the question and the input**. **No hover behaviour.** Not a modal.
- Panel shows title, numbered steps, then the worked example (problem, working lines, answer).
- Close the panel automatically when the question changes. After closing, refocus the answer input.
- Hints do not pause the timer and are **not counted**.

### 4.5 Results screen (`results.rs`)

Show: score, attempted, correct, incorrect (of which skipped), first-try-correct and first-try accuracy %, total guesses, duration. Keep: Play again (same config, fresh seed), shareable URL. Change "link to change configuration" to point at `/configure/:game` with the same query.

### 4.6 Styling and accessibility

- Settings rows: `fieldset`/`legend` per row; every range input has an accessible name (e.g. "Addition, operand A, minimum").
- ± button: accessible name "Toggle negative sign". Hint panel: labelled region.
- Maintain the existing rules: visible focus, no color-only state, no hover dependence.

---

## 5. Tests to add or update (`cargo test -p engine`)

Update existing tests that referenced `ArithmeticConfig`, `dimension`, or `NoOperationsEnabled`. Add the following (full list: Design 16):

- **Config**: single range applies to all inputs; wrong range counts; `:out` on arithmetic ⇒ `UnsupportedRangeTarget`; `tries` values (`0`, `1`, `100`, `101`, `-1`, `x`); duplicate keys; orphan flag; no rows; **round-trip** parse/serialize; legacy-style URLs behave as documented in section 2.
- **Feasibility**: `len3=1-2`, `sub=1-5,10-20` (no `neg`) ⇒ `NoValidQuestions`; all registry defaults feasible.
- **Targets**: for `:in` components within range; for `:out` norm/percentage within range; Bayes percentage always an exact integer; distractor counts consistent.
- **Arithmetic**: sub non-negative without `neg`; division exact; operands within ranges.
- **Tries**: `tries=1` wrong ⇒ `Exhausted`; `tries=3` ⇒ `Incorrect(2)`, `Incorrect(1)`, `Exhausted`; correct on 2nd try ⇒ `first_try: false`, score +1; `Unlimited` never exhausts; unparseable input does not consume a try.
- **Skip**: counts incorrect and skipped; returns correct answer; rejected after end.
- **Determinism**: question *i* is identical across runs with different wrong-guess/skip histories; same config + seed ⇒ same sequence.
- **Registry/hints**: unique ids; defaults within bounds; each `len2`/`len3`/`pos` has a hint with ≥ 1 step and a non-empty example.
- **Timing**: `GameNotStarted`, `GameAlreadyFinished`, `SubmittedAfterEndTime` for both submit and skip.

---

## 6. Documentation updates

- README: new URL grammar and examples (Design 4.2–4.3), the `tries` semantics, the `/configure/:game` route, and the note that static hosts must serve `index.html` for `/play/...` **and** `/configure/...`.
- State that `dimension=` and rowless Bayes URLs are no longer valid.
- Keep `MVP_design_1.txt` for history or replace it with `MVP_design_2.md`.

---

## 7. Suggested implementation order

1. **Engine config & registry**: `registry.rs`, new `config.rs`, errors; port the existing three games to `SubtypeImpl` with their current behaviour. *Check:* round-trip and parsing tests pass.
2. **Per-question RNG** (`rng.rs`) and `Game` core changes (tries, skip, counters). *Check:* tries/skip/determinism tests pass.
3. **New subtypes and targets**: `sub`, `div`, `len2`/`len3` `:in`/`:out`, `pos` `:in`/`:out`, feasibility checks. *Check:* range and exactness tests pass.
4. **Hints** (`hints.rs`) and registry hookup. *Check:* hint tests pass.
5. **Frontend play loop**: tries feedback, Skip, ± button, hint panel, results. *Check:* manual play with `tries=1`, `3`, `0`.
6. **Settings form**, `/configure/:game` route, presets, copy link. *Check:* form ⇄ URL round-trip; error display on infeasible rows.
7. **Docs and verification** per Design 23:

```bash
cargo fmt --all -- --check
cargo clippy -p engine --all-targets -- -D warnings
cargo test -p engine
cargo check -p frontend --target wasm32-unknown-unknown
cd frontend && trunk build --release
```

---

## 8. Decisions the original agent should preserve

- The engine remains free of Leptos, HTML, URLs, and browser APIs. The settings form reads the registry but contains no game rules.
- The frontend never parses ranges or builds query strings itself; it uses `validate()` and `to_query_pairs()`.
- `now` remains a monotonic `Duration` supplied by the frontend.
- No persistence, no hint counting, no `:out` for arithmetic, no weighted subtype selection (Design 18).
