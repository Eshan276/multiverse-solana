//! World and mask arithmetic. A scenario has at most three binary events and eight worlds; world `w` is a
//! mixed-radix number with event 0 as the least significant digit, and a set of worlds is a `u8` bit mask.

use crate::error::R;
use crate::fail;

pub const MAX_WORLDS: u8 = 8;
pub const MAX_EVENTS: usize = 3;

/// The mask of every world, `2^world_count - 1`.
pub fn root(world_count: u8) -> u8 {
    ((1u16 << world_count) - 1) as u8
}

pub fn contains(mask: u8, world: u8) -> bool {
    world < 8 && (mask >> world) & 1 == 1
}

pub fn is_subset(a: u8, b: u8) -> bool {
    a & !b == 0
}

pub fn is_single_world(mask: u8) -> bool {
    mask != 0 && mask & (mask - 1) == 0
}

pub fn lowest_world(mask: u8) -> u8 {
    mask.trailing_zeros() as u8
}

/// The outcome of the event with `stride` and `outcomes` in world `world`.
pub fn digit(world: u8, stride: u8, outcomes: u8) -> u8 {
    (world / stride) % outcomes
}

/// Every world in which the event with `stride` and `outcomes` has `outcome`.
pub fn worlds_with(world_count: u8, stride: u8, outcomes: u8, outcome: u8) -> u8 {
    (0..world_count)
        .filter(|w| digit(*w, stride, outcomes) == outcome)
        .fold(0, |mask, w| mask | 1 << w)
}

pub fn is_live(mask: u8, possible: u8) -> bool {
    mask & possible != 0
}

pub fn is_collapsed(mask: u8, possible: u8) -> bool {
    mask & possible == possible
}

/// `InvalidMask` unless `mask` is a non-empty subset of `root`.
pub fn check_mask(mask: u8, root: u8) -> R<()> {
    if mask == 0 || mask & !root != 0 {
        fail!(InvalidMask, "InvalidMask({mask})");
    }
    Ok(())
}

/// The parts of a split or merge: non-empty strict subsets of `parent`, live, pairwise disjoint, covering every
/// possible world of `parent`. Dead worlds may ride along without cover.
pub fn check_partition(possible: u8, parent: u8, parts: &[u8]) -> R<()> {
    if parts.is_empty() {
        fail!(EmptyPartition);
    }
    let mut union = 0u8;
    for &part in parts {
        if part == 0 || part == parent || part & !parent != 0 {
            fail!(NotStrictSubset, "NotStrictSubset({part}, {parent})");
        }
        if part & possible == 0 {
            fail!(DeadVerse, "DeadVerse({part})");
        }
        if part & union != 0 {
            fail!(NotDisjoint, "NotDisjoint({part})");
        }
        union |= part;
    }
    let missing = parent & possible & !union;
    if missing != 0 {
        fail!(DoesNotCover, "DoesNotCover({missing})");
    }
    Ok(())
}

/// The single-world masks of `possible`, lowest world first.
pub fn single_worlds(possible: u8) -> Vec<u8> {
    (0..MAX_WORLDS)
        .map(|w| 1u8 << w)
        .filter(|bit| possible & bit != 0)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn partitions() {
        assert!(check_partition(0b1111, 0b1111, &[0b0001, 0b1110]).is_ok());
        assert_eq!(
            check_partition(0b1111, 0b1111, &[0b0001, 0b0110]).unwrap_err().message(),
            "DoesNotCover(8)"
        );
        assert_eq!(
            check_partition(0b1111, 0b1111, &[0b0011, 0b0110]).unwrap_err().message(),
            "NotDisjoint(6)"
        );
        // a dead world may ride along without cover
        assert!(check_partition(0b0111, 0b1111, &[0b0001, 0b0110]).is_ok());
        assert_eq!(single_worlds(0b1010), vec![2, 8]);
        assert_eq!(worlds_with(4, 2, 2, 1), 0b1100);
    }
}
