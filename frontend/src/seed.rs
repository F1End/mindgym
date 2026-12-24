use std::sync::atomic::{AtomicU64, Ordering};

/// Read an explicit numeric seed from the query string.
/// Non-numeric values are rejected by `engine::parse_config` as `InvalidSeed`.
pub fn from_query(params: &[(String, String)]) -> Option<u64> {
    params
        .iter()
        .rev()
        .find(|(key, _)| key == "seed")
        .and_then(|(_, value)| value.parse::<u64>().ok())
}

/// Generate a new client-side seed. `getrandom` is backed by
/// `crypto.getRandomValues` on wasm32.
pub fn generate() -> u64 {
    let mut bytes = [0_u8; 8];
    if getrandom::fill(&mut bytes).is_ok() {
        return u64::from_le_bytes(bytes);
    }

    // This should be unreachable in supported browsers. Keep a deterministic
    // fallback so the UI degrades to a playable game instead of panicking.
    static FALLBACK_COUNTER: AtomicU64 = AtomicU64::new(0);
    let counter = FALLBACK_COUNTER.fetch_add(1, Ordering::Relaxed);
    let millis = web_sys::window()
        .and_then(|window| window.performance())
        .map(|performance| performance.now())
        .unwrap_or(0.0);
    millis.to_bits().rotate_left(17) ^ counter.wrapping_mul(0x9E37_79B9_7F4A_7C15)
}
