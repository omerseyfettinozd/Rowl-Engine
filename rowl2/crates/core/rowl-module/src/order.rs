use std::cmp::Reverse;
use std::collections::BinaryHeap;

/// Orders `0..count` so that every `(first, second)` pair is respected; otherwise the lower
/// number goes first. The same input always gives the same order.
///
/// The error holds the numbers that wait for each other, ascending.
pub(crate) fn order(count: usize, pairs: &[(usize, usize)]) -> Result<Vec<usize>, Vec<usize>> {
    let mut waits = vec![0usize; count];
    let mut next = vec![Vec::new(); count];
    for &(first, second) in pairs {
        waits[second] += 1;
        next[first].push(second);
    }
    let mut ready: BinaryHeap<_> = (0..count).filter(|n| waits[*n] == 0).map(Reverse).collect();
    let mut sorted = Vec::with_capacity(count);
    while let Some(Reverse(n)) = ready.pop() {
        sorted.push(n);
        for &after in &next[n] {
            waits[after] -= 1;
            if waits[after] == 0 {
                ready.push(Reverse(after));
            }
        }
    }
    if sorted.len() == count {
        Ok(sorted)
    } else {
        Err((0..count).filter(|n| waits[*n] > 0).collect())
    }
}
