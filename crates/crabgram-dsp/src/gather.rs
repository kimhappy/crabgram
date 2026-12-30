use core::num::NonZero;

/// Takes a change that arrives over several blocks as one.
///
/// Call [`follow`](Self::follow) once per block.
#[derive(Clone, Debug)]
pub struct Gather<T> {
    taken: T,
    blocks: NonZero<usize>,
    waited: usize,
}

impl<T: Copy + PartialEq> Gather<T> {
    /// `blocks` counts the block in which a change begins.
    #[must_use]
    pub const fn new(value: T, blocks: NonZero<usize>) -> Self {
        Self {
            taken: value,
            blocks,
            waited: 0,
        }
    }

    #[must_use]
    pub const fn taken(&self) -> T {
        self.taken
    }

    pub fn follow(&mut self, value: T, at_once: bool) -> T {
        self.waited = if value == self.taken {
            0
        } else {
            self.waited + 1
        };

        if at_once || self.waited == self.blocks.get() {
            self.taken = value;
            self.waited = 0;
        }

        self.taken
    }
}

#[cfg(test)]
mod tests {
    use rstest::rstest;

    use super::*;
    use crate::time::one_at_least;

    #[rstest]
    #[case::whole(&[(1, 1); 5], &[(0, 0), (0, 0), (1, 1), (1, 1), (1, 1)])]
    #[case::in_parts(&[(1, 0), (1, 1), (1, 1), (1, 1)], &[(0, 0), (0, 0), (1, 1), (1, 1)])]
    #[case::taken_back(&[(1, 0), (1, 0), (0, 0), (0, 1)], &[(0, 0); 4])]
    #[case::in_motion(&[(1, 0), (2, 0), (3, 0), (4, 0), (5, 0), (6, 0)], &[(0, 0), (0, 0), (3, 0), (3, 0), (3, 0), (6, 0)])]
    fn a_change_is_taken_whole_in_the_last_of_its_blocks(
        #[case] values: &[(u8, u8)],
        #[case] expected: &[(u8, u8)],
    ) {
        let mut gather = Gather::new((0, 0), one_at_least(3));
        let taken: Vec<_> = values
            .iter()
            .map(|&value| gather.follow(value, false))
            .collect();

        assert_eq!(taken, expected);
    }

    #[rstest]
    fn a_change_at_once_does_not_wait() {
        let mut gather = Gather::new(0, one_at_least(3));

        assert_eq!(gather.follow(1, false), 0);
        assert_eq!(gather.follow(2, true), 2);
        assert_eq!(gather.follow(3, false), 2);
        assert_eq!(gather.taken(), 2);
    }
}
