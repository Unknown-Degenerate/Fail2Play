//! Ten-column, user-supplied garbage masks in top-to-bottom order.
use super::WIDTH;

pub const FULL_ROW: u16 = (1 << WIDTH) - 1;

pub const FORMATIONS: [&[u16]; 10] = [
    // Playfield 1
    &[
        0b1010101010,
        0b0101010101,
    ],

    // Playfield 2
    &[
        0b0010000100,
        0b0101111010,
        0b1000110001,
    ],

    // Playfield 3
    &[
        0b0000110000,
        0b0011001100,
        0b1100110011,
    ],

    // Playfield 4
    &[
        0b0011111100,
        0b0110110110,
        0b0111111110,
        0b0010110100,
    ],

    // Playfield 5
    &[
        0b1110000111,
        0b1010110101,
        0b1110000111,
    ],

    // Playfield 6
    &[
        0b1000000001,
        0b0111111110,
        0b0111111110,
        0b1010110101,
    ],

    // Playfield 7
    &[
        0b0010000100,
        0b0111001110,
        0b1101111011,
    ],

    // Playfield 8
    &[
        0b1000000001,
        0b1100110011,
        0b1011111101,
    ],

    // Playfield 9
    &[
        0b0111111110,
        0b0111111110,
        0b1010101010,
    ],

    // Playfield 10 — selected only when receiver has 1 or 2 occupied rows
    &[
        0b1000000000,
        0b1000000000,
        0b1000000000,
        0b1000000000,
        0b1000000000,
        0b1000000000,
        0b1000000000,
        0b0101010101,
    ],
];

/// Avoid consecutive identical received layouts. Formation 10 is eligible
/// only with one or two occupied settled rows on the recipient's actual board.
pub fn select(occupied: usize, last: Option<usize>, entropy: u64) -> usize {
    let eligible = if (1..=2).contains(&occupied) { 10 } else { 9 };
    let excluded = last.filter(|&index| index < eligible);
    let available = eligible - if excluded.is_some() { 1 } else { 0 };
    let mut index = (entropy % available as u64) as usize;
    if excluded.is_some_and(|previous| index >= previous) {
        index += 1;
    }
    index
}

/// Resize a selected special formation to precisely the cascade clear height.
/// Repeat its top-to-bottom motif rather than appending ordinary garbage.
pub fn sized_formation(index:usize, rows:u8)->impl Iterator<Item=u16> {
    FORMATIONS[index].iter().copied().cycle().take(rows as usize)
}

/// Formation 10 still requires an eligible receiver, and is never truncated.
pub fn select_sized(occupied:usize,last:Option<usize>,entropy:u64,rows:u8)->usize {
    select(if rows<8 {0}else{occupied},last,entropy)
}

/// Per-player, per-duel exact-quad cycle. Other clears do not change it.
#[derive(Debug, Default, Clone)]
pub struct AttackCycle {
    quads: u8,
}

impl AttackCycle {
    pub fn reset(&mut self) { self.quads = 0; }

    pub fn attack(&mut self, cleared: u32) -> Attack {
        match cleared {
            2 | 3 => Attack { lines:cleared-1, patterns:0 , ..Attack::default() },
            4 => {
                self.quads += 1;
                if self.quads == 4 {
                    self.reset();
                    Attack { lines:0, patterns:1, ..Attack::default() }
                } else {
                    Attack { lines:3, patterns:0, ..Attack::default() }
                }
            }
            5..=20 => Attack::cascade(cleared as u8),
            _ => Attack::default(),
        }
    }
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct Attack {
    pub lines: u32,
    pub patterns: u32,
    // Four exact-height cascade requests, each in a five-bit slot.
    pub cascades: u32,
}
impl Attack {
    pub fn cascade(rows:u8)->Self {
        let mut a=Self::default();
        if (5..=20).contains(&rows) {a.cascades=rows as u32;}
        a
    }
    pub fn cascade_sizes(self)->impl Iterator<Item=u8> {
        (0..4).map(move |i|((self.cascades>>(5*i))&31) as u8)
            .filter(|n|(5..=20).contains(n))
    }
    pub fn is_empty(self) -> bool {
        self.lines == 0 && self.patterns == 0 && self.cascade_sizes().next().is_none()
    }
    pub fn accumulate(&mut self, other: Self) {
        self.lines = self.lines.saturating_add(other.lines).min(32);
        self.patterns = self.patterns.saturating_add(other.patterns).min(4);
        let packed=self.cascade_sizes().chain(other.cascade_sizes()).take(4)
            .enumerate().fold(0u32,|bits,(i,n)|bits|((n as u32)<<(5*i)));
        self.cascades=packed;
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn masks_are_nonempty_incomplete_and_fit_the_well() {
        assert_eq!(WIDTH, 10);
        assert_eq!(FORMATIONS.len(), 10);
        assert_eq!(FORMATIONS.map(|f| f.len()), [2,3,3,4,3,4,3,3,3,8]);
        for (index, formation) in FORMATIONS.iter().enumerate() {
            assert!(!formation.is_empty());
            assert!(FORMATIONS[..index].iter().all(|other| other != formation));
            for &row in *formation {
                assert!(row > 0 && row < FULL_ROW);
            }
        }
    }
    #[test]
    fn formation_selection_has_no_repeats_and_respects_receiver_eligibility() {
        for occupied in 0..=super::super::HEIGHT {
            let eligible = if occupied == 1 || occupied == 2 { 10 } else { 9 };
            for last in std::iter::once(None).chain((0..10).map(Some)) {
                let choices: std::collections::HashSet<_> =
                    (0..90).map(|entropy| select(occupied,last,entropy)).collect();
                let expected: std::collections::HashSet<_> =
                    (0..eligible).filter(|&index| Some(index) != last).collect();
                assert_eq!(choices, expected);
            }
        }
    }
    #[test]
    fn every_fourth_quad_sends_a_formation_other_quads_send_three_rows() {
        let mut cycle=AttackCycle::default();
        for number in 1..=16 {
            assert_eq!(cycle.attack(4), if number % 4 == 0 {
                Attack { lines:0, patterns:1 , ..Attack::default() }
            } else {
                Attack { lines:3, patterns:0 , ..Attack::default() }
            });
            assert_eq!(cycle.attack(0), Attack::default());
            assert_eq!(cycle.attack(1), Attack::default());
            assert_eq!(cycle.attack(2), Attack { lines:1, patterns:0 , ..Attack::default() });
            assert_eq!(cycle.attack(3), Attack { lines:2, patterns:0 , ..Attack::default() });
        }
    }
    #[test]
    fn reset_discards_partial_cycle_and_players_count_independently() {
        let mut a=AttackCycle::default();
        let mut b=AttackCycle::default();
        for _ in 0..3 { a.attack(4); }
        assert_eq!(b.attack(4), Attack { lines:3, patterns:0 , ..Attack::default() });
        assert_eq!(a.attack(4), Attack { lines:0, patterns:1 , ..Attack::default() });
        for _ in 0..3 { a.attack(4); }
        a.reset();
        assert_eq!(a.attack(4), Attack { lines:3, patterns:0 , ..Attack::default() });
    }
    #[test]
    fn cascade_is_always_exact_height_special_and_does_not_count_as_quad() {
        let mut c=AttackCycle::default();
        assert_eq!(c.attack(6),Attack::cascade(6));
        assert_eq!(c.attack(4),Attack { lines:3, patterns:0, ..Attack::default() });
        assert_eq!(c.attack(8),Attack::cascade(8));
        assert_eq!(c.attack(7),Attack::cascade(7));
        assert_eq!(c.attack(4),Attack { lines:3, patterns:0, ..Attack::default() });
        assert_eq!(c.attack(20),Attack::cascade(20));
        assert_eq!(c.attack(4),Attack { lines:3, patterns:0, ..Attack::default() });
        assert_eq!(c.attack(4),Attack { lines:0, patterns:1, ..Attack::default() });
        for rows in 5..=20 {
            for occupied in 0..=20 {
                for seed in 0..90{
                    let i=select_sized(occupied,Some(3),seed,rows);
                    assert_ne!(i,3);
                    assert!(i!=9||(rows>=8&&(1..=2).contains(&occupied)));
                    let masks:Vec<_>=sized_formation(i,rows).collect();
                    assert_eq!(masks.len(),rows as usize);
                    assert!(masks.iter().all(|&m|m>0&&m<FULL_ROW));
                }
            }
        }
    }
    #[test]
    fn cascade_queue_preserves_sizes_and_caps_at_four() {
        let mut a=Attack::cascade(5);
        for n in [11,7,20,8] {a.accumulate(Attack::cascade(n));}
        assert_eq!(a.cascade_sizes().collect::<Vec<_>>(),vec![5,11,7,20]);
    }
    #[test]
    fn independent_attack_queue_caps() {
        let mut a = Attack { lines:31, patterns:3 , ..Attack::default() };
        a.accumulate(Attack { lines:5, patterns:5 , ..Attack::default() });
        assert_eq!(a, Attack { lines:32, patterns:4 , ..Attack::default() });
    }
}
