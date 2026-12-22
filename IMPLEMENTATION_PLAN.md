# Implementation Plan — mindgym MVP

## Decisions locked in

- **Static CSR only**: no `server/` crate, no backend, no DB/sessions.
- **Frontend**: latest stable **Leptos 0.8.23** (`0.9.0-rc1` is still pre-release) with `leptos_router 0.8`, built with **Trunk 0.22.1**.
- **Bayes MVP**: natural-frequency question with an **integer percentage answer**.
- **Linear Algebra MVP**: vector length with **exact integer norms** (Pythagorean vectors), so no decimal tolerance.
- **Question progression**: every successful submission advances to the next question, correct or not. This keeps the generated sequence dependent only on `GameConfig + Seed + submission count`.
- **Config parsing**: the frontend decodes the URL; the engine validates parsed query pairs, never a URL string.

---

## 1. Toolchain and workspace setup

1. Install missing tooling:
   ```bash
   rustup target add wasm32-unknown-unknown
   cargo install trunk --locked
   ```
2. Create the workspace:
   ```text
   mindgym/
   ├── Cargo.toml                # workspace: engine + frontend
   ├── engine/
   │   ├── Cargo.toml            # no leptos/wasm/web dependencies
   │   └── src/
   │       ├── lib.rs
   │       ├── core.rs           # Game trait, GameState, Question, AnswerResult
   │       ├── config.rs         # GameConfig + query-pair parsing
   │       ├── errors.rs         # ConfigError, GameError, RangeErrorReason
   │       ├── answer.rs         # Answer parsing and exact comparison
   │       ├── arithmetic.rs
   │       ├── bayes.rs
   │       └── linear_algebra.rs
   ├── frontend/
   │   ├── Cargo.toml
   │   ├── Trunk.toml
   │   ├── index.html
   │   ├── style.css
   │   └── src/
   │       ├── main.rs
   │       ├── app.rs / routes
   │       ├── clock.rs          # monotonic performance.now() wrapper
   │       ├── seed.rs           # explicit seed or browser randomness
   │       └── components/
   ├── .gitignore                # target/, frontend/dist/, trunk artifacts
   └── README.md
   ```
3. Do **not** create `server/`; only document its reserved future location in the README.

---

## 2. Define the engine contract first

Add this before implementing games, matching Sections 6 and 21:

```rust
pub fn create_game(config: GameConfig, seed: u64)
    -> Result<Box<dyn Game>, ConfigError>;

pub trait Game {
    fn start(&mut self, now: Duration);
    fn tick(&mut self, now: Duration) -> GameState;
    fn current_question(&self) -> Option<&Question>;
    fn submit_answer(&mut self, raw: &str, now: Duration)
        -> Result<AnswerResult, GameError>;
    fn state(&self) -> GameState;
    fn is_finished(&self) -> bool;
}
```

Key points:

- `now` is a monotonic duration supplied by the frontend, not wall-clock time. This keeps the engine deterministic and unit-testable.
- The engine stores start/end time and rejects answers after the end.
- `submit_answer` owns parsing, validation, scoring, counters, and progression.
- `Answer` internally supports `Integer` and `Decimal`; MVP comparisons are exact. Decimal parsing is implemented without `f64` precision loss.
- `Question` holds structured prompt data (`Arithmetic { .. }`, `Bayes { .. }`, `VectorLength { .. }`), not HTML.
- `create_game` uses `rand_chacha` (or equivalent seeded PRNG); the engine never generates its own seed.
- `ConfigError` and `GameError` use `thiserror` and remain separate.

---

## 3. Configuration model

Use `engine::config::parse_config(game_type, query_pairs)` where `query_pairs` is already URL-decoded.

Defaults and validation:

| Setting | Rule |
|---|---|
| `duration` | Default `60`; valid positive range, e.g. `5..=600` |
| Arithmetic `add` / `mul` | `min-max`, `min <= max`, non-negative, bounded |
| No operations | `ConfigError::NoOperationsEnabled` |
| Bayes | `duration` only for MVP; generation parameters internal |
| Linear algebra `dimension` | Default `2`; allow `2` or `3` for MVP |
| Unknown parameters | Ignored |
| Missing required values | Clear `ConfigError` |

Arithmetic config keeps fields for subtraction/division internally for future extension, but only `add` and `mul` are parsed/exposed in the MVP.

---

## 4. Implement games

**Arithmetic**
- Uniformly choose an enabled operation; choose each operand independently from its configured range.
- Render structured operands/operator; integer answer.
- Add future subtraction/division fields without changing the trait.

**Bayes (percentage answer)**
- Generate a natural-frequency scenario: population size, sick count, true positives, false positives.
- Construct counts so `true_positives / (true_positives + false_positives) * 100` is an exact integer.
- Prompt example: "Of 1,000 people, 200 have a condition. 30 of them test positive; 70 of the healthy people test positive. What percentage of positive-testing people have the condition?"
- Answer is an integer percentage, validated against the constructed posterior exactly.

**Linear Algebra**
- Generate dimension 2 or 3 vectors from Pythagorean tuples, with random scale, component order, and sign.
- Ensure the norm is a positive integer.
- Prompt: `v = (3, 4)` / `||v|| = ?`
- Accept integer or decimal-equivalent input (`5` or `5.0`).

---

## 5. Increase engine confidence with tests

Native tests only, no browser required:

- Configuration: valid configs, invalid ranges, missing settings, invalid durations, unknown game type, ignored unknown params, no operations enabled.
- Seeded reproducibility: same config + seed produces identical question sequences.
- Arithmetic: operands always inside configured ranges; correct/incorrect validation.
- Bayes: posterior is always an integer percentage; answer validation; generated values coherent.
- Linear Algebra: generated norm is exact; dimensions 2/3 behave correctly.
- Scoring: correct `+1`, incorrect `0`, counters accurate.
- Timing: fake `Duration` values verify start, tick, finish, and `SubmittedAfterEndTime`.
- Error behavior: finished game, malformed answer, no current question.

---

## 6. Build the frontend shell

1. Add `leptos` 0.8 CSR, `leptos_router` 0.8, `web-sys`, `wasm-bindgen`, `getrandom` (or browser crypto), and `console_error_panic_hook`.
2. Add routes:
   - `/` → home with preset links.
   - `/play/:game` → game screen.
3. Home presets:
   - `/play/arithmetic?add=99-999&mul=10-99&duration=60`
   - `/play/arithmetic?add=10-99&mul=2-20&duration=60`
   - `/play/bayes?duration=60`
   - `/play/linear-algebra?dimension=2&duration=60`
   - optional `/play/linear-algebra?dimension=3&duration=60`
4. Parse path/query, then call engine config validation. Show a readable configuration error and a link home on failure.
5. Generate seed:
   - `seed` query param wins if present.
   - Otherwise generate a random `u64` client-side and pass it to `create_game`.

---

## 7. Implement the play loop

- Show an explicit **Start** screen with config summary.
- On start:
  - capture monotonic clock value,
  - call `engine.start(now)`,
  - start a ~100ms interval,
  - focus the answer input.
- On each tick:
  - call `engine.tick(now)`,
  - update timer/state,
  - stop the interval and show results when finished.
- Answer form:
  - `Enter` submits,
  - filter keystrokes to digits, optional leading `-`, and one `.`,
  - block submission of lone `-`/`.`,
  - defer authoritative parsing to the engine,
  - use `inputmode="numeric"` for Arithmetic/Bayes and `inputmode="decimal"` for Linear Algebra.
- Submission:
  - update score/counters and feedback immediately,
  - clear input and refocus,
  - show correct/incorrect using text/icon as well as color,
  - advance to the next question.
- Results screen:
  - score, attempted, correct, incorrect, duration,
  - Play again with a fresh seed,
  - link to change configuration,
  - shareable configuration URL.

---

## 8. Styling and accessibility

- Single-column responsive layout, mobile-first.
- Desktop and portrait mobile both first-class.
- Semantic HTML: `main`, `header`, `form`, `label`, `button`.
- Visible focus states, large touch targets, no hover-dependent behavior.
- `aria-live` for feedback and timer status.
- Sufficient contrast; correctness not communicated by color alone.
- Minimal visual chrome matching the mockups in Section 13.

---

## 9. Documentation and deployment

- README: setup, test, build, run commands, URL examples, seed behavior.
- Document that static hosts must serve `index.html` for `/play/...` deep links; for GitHub Pages this means a `404.html` fallback or an equivalent rewrite.
- Note that `server/` remains a reserved, unbuilt slot.
- Keep the design file as-is.

---

## 10. Verification checklist

```bash
cargo fmt --all -- --check
cargo clippy -p engine --all-targets -- -D warnings
cargo test -p engine
cargo check -p frontend --target wasm32-unknown-unknown
cd frontend && trunk build --release
```

Then manually verify:

- all three games start and finish correctly,
- score/counters/timer update,
- wrong and right answers behave as specified,
- malformed and late answers are rejected,
- same seeded URL reproduces the same sequence,
- layout works on desktop and narrow mobile widths,
- keyboard-only play works.

---

## Remaining items to confirm during implementation

- **Deployment host**: determines whether deep-link fallback is a `404.html` copy, host rewrite, or hash routing.
- **Incorrect-answer feedback**: recommended to show the correct answer briefly and in the results summary.
- **Bayes query surface**: recommended MVP is `bayes?duration=60`; additional difficulty parameters can be added after the generator is locked down.
