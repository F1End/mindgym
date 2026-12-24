# mindgym

A static, URL-configurable set of skill drills for arithmetic, Bayes reasoning,
and vector lengths.

The game engine is plain Rust and has no browser or framework dependencies. The
frontend is a Leptos/Wasm single-page app built with Trunk, so the entire app can
be hosted as static files.

## Requirements

- Rust stable
- The `wasm32-unknown-unknown` target
- Trunk 0.22 or newer

```sh
rustup target add wasm32-unknown-unknown
cargo install trunk --locked
```

## Development

```sh
cd frontend
trunk serve --open
```

Trunk serves the app at <http://127.0.0.1:8080>. Choose a game on the home page
to open its settings form, or follow a preset directly.

## Build

```sh
cd frontend
trunk build --release
```

For GitHub Pages project sites, set `APP_BASE` to the repository name so all
routes and assets resolve under that prefix:

```sh
cd frontend
APP_BASE=/mindgym trunk build --release --public-url "$APP_BASE/"
cp dist/index.html dist/404.html
```

The deployable static site is written to `frontend/dist`. Game URLs use real
paths such as `/configure/arithmetic` and `/play/arithmetic`, so configure the
static host to rewrite unmatched routes to `index.html` (SPA fallback; `404.html`
does this on GitHub Pages). The GitHub Actions deploy workflow in
`.github/workflows/deploy.yml` handles this automatically.

## Test

```sh
cargo test -p engine
```

The engine tests cover configuration parsing and canonical serialization,
registry defaults and hints, seeded reproducibility, answer validation, scoring,
tries and skipping, timing, and late-answer rejection.

## Game configuration

Games live at `/configure/<game>` (settings form) and `/play/<game>` (play
screen). The settings form builds a canonical config using the engine's
`parse_config` and `to_query_pairs`; the engine owns all parsing and validation.

Common parameters:

| Parameter | Meaning | Default |
| --- | --- | --- |
| `duration` | Length in seconds, 5–600 | 60 |
| `tries` | Tries per question; `0` means unlimited, max 100 | 1 |
| `seed` | Optional unsigned 64-bit integer for reproducibility | random |

At least one subtype row must be enabled. Each row parameter uses inclusive
integer ranges `min-max` (a single range applies to every input of that row).

| Game | Subtype | Parameter | Input range | Answer range (`:out`) |
| --- | --- | --- | --- | --- |
| arithmetic | Addition | `add` | A 0–100000, B 0–100000 | — |
| arithmetic | Subtraction | `sub` | A 0–100000, B 0–100000 | — |
| arithmetic | Multiplication | `mul` | A 0–100000, B 0–100000 | — |
| arithmetic | Division | `div` | Divisor 1–10000, Quotient 0–10000 | — |
| linear-algebra | 2D vector length | `len2` | Components 1–100 | Length 1–200 |
| linear-algebra | 3D vector length | `len3` | Components 1–100 | Length 1–200 |
| bayes | Positive predictive value | `pos` | True positives 1–1000, False positives 1–1000 | Percentage 1–99 |

Multiple ranges in a row are comma-separated, e.g. `pos=1-50,1-50`. Append
`:out` to target the answer range instead, e.g. `pos=30:out` or
`len3=5-30:out`.

Flags are appended as `<subtype>_<flag>=1`:

| Flag | Meaning |
| --- | --- |
| `sub_neg` | Allow negative subtraction answers (independent A and B draws) |

Examples:

```text
/configure/arithmetic
/play/arithmetic?add=10-99&mul=2-20&sub=5-20&sub_neg=1&tries=1&duration=60
/play/bayes?pos=30:out&tries=0&duration=60
/play/linear-algebra?len2=1-20&len3=5-30:out&duration=60
```

On the play screen, Skip reveals the answer and counts as incorrect; hints for
Bayes and linear-algebra questions toggle by click/tap without affecting score
or timer; the ± button makes negative answers easy to enter on a phone.

## Reproducible seeds

Add a numeric `seed=42` to any play URL to reproduce its exact question
sequence. Question *i* uses its own RNG derived only from `(seed, i)`, so wrong
guesses and skipped questions do not change the following question. Non-numeric
seed values are rejected as `InvalidSeed`. Without `seed`, each visit uses a
fresh random sequence.

## Workspace layout

- `engine/` — framework-agnostic game logic, registry, configuration, timing, and tests
- `frontend/` — Leptos CSR app with settings form, play screen, hints, clock, and seed handling
- `DESIGN_CHANGES_v1_to_v2.md` — v1-to-v2 change notes
- `MVP_design_2.md` — authoritative v2 product and technical design
