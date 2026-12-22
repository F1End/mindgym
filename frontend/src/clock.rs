use std::time::Duration;

/// Monotonic browser clock. `performance.now()` keeps counting while the tab is
/// backgrounded, which is the required timing semantics for the MVP.
pub fn now() -> Duration {
    let millis = web_sys::window()
        .and_then(|window| window.performance())
        .map(|performance| performance.now())
        .unwrap_or(0.0);

    if millis.is_finite() && millis > 0.0 {
        Duration::from_secs_f64(millis / 1_000.0)
    } else {
        Duration::ZERO
    }
}
