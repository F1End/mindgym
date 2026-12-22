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

Trunk serves the app at <http://127.0.0.1:8080>. Presets are available on the
home page; append query parameters directly to a play URL to customize a game.

## Build

```sh
cd frontend
trunk build --release
```

The deployable static site is written to `frontend/dist`. Game URLs use real
paths such as `/play/arithmetic`, so configure the static host to rewrite
unmatched routes to `index.html` (SPA fallback) when deploying.

## Test

```sh
cargo test -p engine
```

The engine tests cover configuration parsing, seeded reproducibility, answer
validation, scoring, timing, and late-answer rejection.

## Game configuration

Games live at `/play/<game>` and read configuration from the query string. The
engine receives decoded key/value pairs and is responsible for validation.

### Arithmetic

At least one of `add` or `mul` is required. Ranges are inclusive `min-max`,
where `0 <= min <= max <= 9999`.

| Parameter | Meaning | Default |
| --- | --- | --- |
| `add` | Addition operand range | disabled |
| `mul` | Multiplication operand range | disabled |
| `duration` | Length in seconds, 5–600 | 60 |

```text
/play/arithmetic?add=99-999&mul=10-99&duration=60
```

### Bayes

Natural-frequency questions have exactly one integer-percentage answer.

| Parameter | Meaning | Default |
| --- | --- | --- |
| `duration` | Length in seconds, 5–600 | 60 |

```text
/play/bayes?duration=60
```

### Linear algebra

`dimension` must be `2` or `3`. MVP vectors are generated so their Euclidean
length is an exact integer.

| Parameter | Meaning | Default |
| --- | --- | --- |
| `dimension` | Vector dimension, 2 or 3 | 2 |
| `duration` | Length in seconds, 5–600 | 60 |

```text
/play/linear-algebra?dimension=3&duration=60
```

## Reproducible seeds

Add `seed=42` to any play URL to reproduce its exact question sequence. Numeric
seeds are used directly; other strings are hashed. Without `seed`, each visit
uses a fresh random sequence.

## Workspace layout

- `engine/` — framework-agnostic game logic, configuration, timing, and tests
- `frontend/` — Leptos CSR app, clock, seed handling, and rendering
- `IMPLEMENTATION_PLAN.md` — implementation design and decisions
- `MVP_design_1.txt` — original product specification
