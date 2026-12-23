//! Vector arithmetic.

use std::simd::{Simd, num::SimdFloat};

/// The sum of the 16 lanes of `vector`, added in a tree: halves, then quarters, so that the adds
/// need not wait on one another.
#[must_use]
#[inline]
pub fn tree_sum(vector: Simd<f64, 16>) -> f64 {
    let lanes = vector.to_array();
    let halves = Simd::<f64, 8>::from_slice(&lanes[..8]) + Simd::<f64, 8>::from_slice(&lanes[8..]);
    let halves = halves.to_array();
    let quarters =
        Simd::<f64, 4>::from_slice(&halves[..4]) + Simd::<f64, 4>::from_slice(&halves[4..]);

    quarters.reduce_sum()
}

#[cfg(test)]
mod tests {
    use core::array;

    use rstest::rstest;

    use super::*;

    #[rstest]
    fn every_lane_is_added_once() {
        let powers = array::from_fn(|lane| f64::from(1_u32 << lane));

        assert_eq!(tree_sum(Simd::from_array(powers)), 65_535.0);
    }
}
