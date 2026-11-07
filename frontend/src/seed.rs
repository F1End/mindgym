use std::sync::atomic::{AtomicU64, Ordering};

/// Read an explicit seed from the query string. Numeric seeds are used as-is;
/// other strings are hashed deterministically so a shareable seed parameter
/// still reproduces the same game.
pub fn from_query(params: &[(String, String)]) -> Option<u64> {
    let raw = params
        .iter()
        .rev()
        .find(|(key, _)| key == "seed")
        .map(|(_, value)| value.as_str())?;

    Some(
        raw.parse::<u64>()
            .unwrap_or_else(|_| fnv1a_64(raw.as_bytes())),
    )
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

fn fnv1a_64(bytes: &[u8]) -> u64 {
    let mut hash = 0xcbf2_9ce4_8422_2325_u64;
    for byte in bytes {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    hash
}
