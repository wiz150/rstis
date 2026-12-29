//! Deterministic 7-bag randomizer: seven pieces are shuffled, drawn one by one,
//! and the bag is refilled once empty.

use rand::rngs::StdRng;
use rand::seq::SliceRandom;
use rand::SeedableRng;

use crate::piece::PieceType;

/// Produces piece types in 7-bag order.
pub struct Randomizer {
    rng: StdRng,
    bag: Vec<PieceType>,
}

impl Randomizer {
    /// Randomizer seeded from OS entropy.
    pub fn new() -> Self {
        Self::with_seed(rand::random::<u64>())
    }

    /// Randomizer with a fixed seed (tests, replays).
    pub fn with_seed(seed: u64) -> Self {
        Self {
            rng: StdRng::seed_from_u64(seed),
            bag: Vec::with_capacity(PieceType::ALL.len()),
        }
    }

    /// Next piece type from the current bag.
    pub fn draw(&mut self) -> PieceType {
        if self.bag.is_empty() {
            self.bag = PieceType::ALL.to_vec();
            self.bag.shuffle(&mut self.rng);
        }
        self.bag.pop().expect("bag is refilled before every pop")
    }
}

impl Default for Randomizer {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sorted_all() -> Vec<PieceType> {
        let mut all = PieceType::ALL.to_vec();
        all.sort();
        all
    }

    #[test]
    fn each_bag_contains_every_piece_once() {
        let mut randomizer = Randomizer::with_seed(7);
        let mut bag: Vec<PieceType> = Vec::new();

        for _ in 0..70 {
            bag.push(randomizer.draw());
            if bag.len() == PieceType::ALL.len() {
                let mut drawn = bag.clone();
                drawn.sort();
                assert_eq!(drawn, sorted_all(), "bag was not a complete 7-bag");
                bag.clear();
            }
        }
    }

    #[test]
    fn sequence_is_deterministic_for_a_seed() {
        let mut first = Randomizer::with_seed(123);
        let mut second = Randomizer::with_seed(123);
        let a: Vec<_> = (0..40).map(|_| first.draw()).collect();
        let b: Vec<_> = (0..40).map(|_| second.draw()).collect();
        assert_eq!(a, b);
    }
}
