//! Where stepping lands. A double-page spread pairs off from page two, so the
//! cover stays alone and every later spread starts on an odd index.

pub fn spread_start(at: usize) -> usize {
    if at == 0 || at % 2 == 1 { at } else { at - 1 }
}

/// The page the next step shows, or `None` once the end is already on screen.
pub fn step_forward(at: usize, total: usize, double: bool) -> Option<usize> {
    let next = match (double, at) {
        (false, _) => at + 1,
        (true, 0) => 1,
        (true, _) => spread_start(at) + 2,
    };

    (next < total).then_some(next)
}

/// The page a step back shows, or `None` from the first.
pub fn step_back(at: usize, double: bool) -> Option<usize> {
    match (double, at) {
        (_, 0) => None,
        (false, _) => Some(at - 1),
        (true, 1 | 2) => Some(0),
        (true, _) => Some(spread_start(at) - 2),
    }
}

/// Whether the last page is on screen, which in a spread it can be without being
/// the current index.
pub fn shows_last(at: usize, total: usize, double: bool) -> bool {
    if total == 0 {
        return false;
    }

    let last_visible = if double && at > 0 {
        spread_start(at) + 1
    } else {
        at
    };

    last_visible >= total - 1
}

#[cfg(test)]
mod tests {
    use super::*;

    fn forward(total: usize, double: bool) -> Vec<usize> {
        let mut seen = vec![0];
        while let Some(next) = step_forward(seen[seen.len() - 1], total, double) {
            seen.push(next);
        }
        seen
    }

    #[test]
    fn single_pages_step_one_at_a_time() {
        assert_eq!(forward(4, false), [0, 1, 2, 3]);
        assert_eq!(step_back(3, false), Some(2));
        assert_eq!(step_back(0, false), None);
    }

    #[test]
    fn spreads_never_repeat_or_skip_a_page() {
        assert_eq!(forward(1, true), [0]);
        assert_eq!(forward(2, true), [0, 1]);
        assert_eq!(forward(5, true), [0, 1, 3]);
        assert_eq!(forward(6, true), [0, 1, 3, 5]);
    }

    #[test]
    fn a_spread_steps_the_same_from_either_of_its_pages() {
        assert_eq!(step_forward(1, 9, true), Some(3));
        assert_eq!(step_forward(2, 9, true), Some(3));
        assert_eq!(step_back(1, true), Some(0));
        assert_eq!(step_back(2, true), Some(0));
        assert_eq!(step_back(3, true), Some(1));
        assert_eq!(step_back(4, true), Some(1));
    }

    #[test]
    fn the_last_spread_shows_the_last_page() {
        assert!(shows_last(3, 5, true));
        assert!(shows_last(5, 6, true));
        assert!(!shows_last(1, 5, true));
        assert!(!shows_last(0, 2, true));
        assert!(shows_last(0, 1, true));
        assert!(!shows_last(3, 5, false));
        assert!(shows_last(4, 5, false));
        assert!(!shows_last(0, 0, true));
    }

    #[test]
    fn stepping_ends_exactly_where_the_last_page_shows() {
        for double in [false, true] {
            for total in 1..12 {
                for at in 0..total {
                    assert_eq!(
                        step_forward(at, total, double).is_none(),
                        shows_last(at, total, double),
                        "at {at} of {total}, double {double}"
                    );
                }
            }
        }
    }
}
