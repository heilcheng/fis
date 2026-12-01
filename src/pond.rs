//! The plain ASCII pond on the new-tab surface: still water and a few small fish.
//!
//! This module is the model. The water is laid out once per window size. Each fish is its
//! own small label that the window code only moves, so the pond costs almost no CPU.

/// Seconds between steps.
pub const STEP: f64 = 0.2;
const RIGHT: [&str; 3] = ["><>", "><(('>", "}}><>"];
const LEFT: [&str; 3] = ["<><", "<'))><", "<><{{"];

fn hash(a: usize, b: usize) -> f64 {
    let mut h = (a as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ (b as u64).wrapping_mul(0xC2B2_AE3D_27D4_EB4F);
    h ^= h >> 29;
    h = h.wrapping_mul(0xBF58_476D_1CE4_E5B9);
    h ^= h >> 32;
    (h % 10_000) as f64 / 10_000.
}
pub struct Fish {
    pub row: usize,
    pub x: f64,
    speed: f64,
    sprite: usize,
}
impl Fish {
    pub fn text(&self) -> &'static str {
        if self.speed > 0. { RIGHT[self.sprite] } else { LEFT[self.sprite] }
    }
}
/// A rectangle of cells kept empty for the search field: left, top, right, bottom.
pub type Clear = (usize, usize, usize, usize);
pub struct Pond {
    pub columns: usize,
    pub rows: usize,
    clear: Clear,
    pub fish: Vec<Fish>,
}
impl Pond {
    pub fn new(columns: usize, rows: usize, clear: Clear) -> Pond {
        let free: Vec<usize> = (1..rows.saturating_sub(1)).filter(|r| *r < clear.1 || *r > clear.3).collect();
        let count = if free.is_empty() { 0 } else { (rows / 4).clamp(3, 14) };
        let fish = (0..count)
            .map(|i| Fish {
                row: free[(hash(i, 11) * free.len() as f64) as usize % free.len()],
                x: hash(i, 5) * columns as f64,
                // Slow enough to read as drifting.
                speed: if hash(i, 3) < 0.5 { 1. } else { -1. } * (0.12 + hash(i, 7) * 0.28),
                sprite: (hash(i, 13) * 3.) as usize % 3,
            })
            .collect();
        Pond { columns, rows, clear, fish }
    }
    /// The still water: short ripples, specks and the odd bubble.
    pub fn water(&self) -> String {
        let (left, top, right, bottom) = self.clear;
        let mut text = String::with_capacity((self.columns + 1) * self.rows);
        for r in 0..self.rows {
            for c in 0..self.columns {
                let (x, y) = (c as f64, r as f64);
                let ripple = (x * 0.19 + (y * 0.9).sin() * 2.2).sin() + (y * 1.7 + x * 0.045).sin();
                let cleared = c >= left && c <= right && r >= top && r <= bottom;
                text.push(if cleared {
                    ' '
                } else if ripple > 1.62 {
                    '~'
                } else if hash(c, r) < 0.009 {
                    '.'
                } else if hash(r + 77, c) < 0.0025 {
                    'o'
                } else {
                    ' '
                });
            }
            text.push('\n');
        }
        text
    }
    pub fn step(&mut self) {
        let edge = self.columns as f64 + 2.;
        for f in &mut self.fish {
            f.x += f.speed;
            if f.x > edge {
                f.x = -8.;
            } else if f.x < -8. {
                f.x = edge;
            }
        }
    }
}
#[test]
fn fish_keep_out_of_the_search_field() {
    let mut pond = Pond::new(120, 50, (30, 15, 90, 30));
    assert_eq!(pond.water().lines().count(), 50);
    assert!(pond.water().lines().all(|l| l.len() == 120));
    assert!(pond.water().lines().skip(15).take(16).all(|l| l[30..=90].trim().is_empty()));
    assert!(!pond.fish.is_empty());
    for _ in 0..4000 {
        pond.step();
        assert!(pond.fish.iter().all(|f| f.row < 15 || f.row > 30));
        assert!(pond.fish.iter().all(|f| f.x >= -9. && f.x <= 123.));
    }
    assert!(pond.fish.iter().all(|f| RIGHT.contains(&f.text()) || LEFT.contains(&f.text())));
    assert!(Pond::new(10, 2, (0, 0, 9, 1)).fish.is_empty());
}
