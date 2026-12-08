//! Opening state helpers. Phase values preserve existing checkpoint format.
pub fn valid_phase(phase: u8, ply: usize) -> bool {
    match phase {
        0 => ply < 3,
        1 => ply == 3,
        2 => (3..5).contains(&ply),
        3 => ply == 5,
        4 => ply >= 3,
        _ => false,
    }
}
pub fn actor(phase: u8, side: u8, first_color: u8) -> u8 {
    match phase {
        0 | 3 => 1,
        1 | 2 => 2,
        _ => {
            if side == first_color {
                1
            } else {
                2
            }
        }
    }
}
pub fn after_placement(phase: u8, ply: usize) -> u8 {
    match (phase, ply) {
        (0, 3) => 1,
        (2, 5) => 3,
        _ => phase,
    }
}
pub fn choose_color(phase: u8, color: u8) -> Option<u8> {
    if !(1..=2).contains(&color) {
        return None;
    }
    match phase {
        1 => Some(3 - color),
        3 => Some(color),
        _ => None,
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn direct_choice() {
        assert_eq!(after_placement(0, 3), 1);
        assert_eq!(actor(1, 2, 1), 2);
        assert_eq!(choose_color(1, 1), Some(2));
        assert_eq!(actor(4, 2, 2), 1);
    }
    #[test]
    fn extra_pair() {
        assert!(valid_phase(2, 3));
        assert_eq!(actor(2, 2, 1), 2);
        assert_eq!(after_placement(2, 5), 3);
        assert_eq!(actor(3, 2, 1), 1);
        assert_eq!(choose_color(3, 2), Some(2));
    }
    #[test]
    fn invalid() {
        assert!(!valid_phase(3, 4));
        assert_eq!(choose_color(2, 1), None);
        assert_eq!(choose_color(1, 0), None);
    }
}
