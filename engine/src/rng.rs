use rand::SeedableRng;
use rand_chacha::ChaCha8Rng;

const GOLDEN_RATIO_64: u64 = 0x9E37_79B9_7F4A_7C15;

/// Derives the RNG for question `index` purely from `(seed, index)` using a
/// fixed splitmix64 mix. This is part of the seeded-URL contract: changing the
/// mixing function changes every existing `seed=` sequence.
pub fn question_rng(seed: u64, index: u64) -> ChaCha8Rng {
    ChaCha8Rng::seed_from_u64(mix(seed, index))
}

fn mix(seed: u64, index: u64) -> u64 {
    let mut z = seed ^ index.wrapping_mul(GOLDEN_RATIO_64);
    z = z.wrapping_add(GOLDEN_RATIO_64);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

#[cfg(test)]
mod tests {
    use super::*;
    use rand::Rng;

    #[test]
    fn question_rng_is_pure_in_seed_and_index() {
        let mut first = question_rng(42, 3);
        let mut second = question_rng(42, 3);
        let mut different = question_rng(42, 4);
        assert_eq!(
            (0..8).map(|_| first.random::<u64>()).collect::<Vec<_>>(),
            (0..8).map(|_| second.random::<u64>()).collect::<Vec<_>>()
        );
        assert_ne!(
            question_rng(42, 3).random::<u64>(),
            different.random::<u64>()
        );
    }
}
