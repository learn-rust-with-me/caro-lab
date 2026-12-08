use crate as engine;
use crate::{Board, Rule, N};
#[derive(Clone, Copy, Debug)]
pub struct Profile {
    pub name: &'static str,
    pub attack: i64,
    pub defense: i64,
}
pub const PROFILES: [Profile; 3] = [
    Profile {
        name: "balanced-v1",
        attack: 100,
        defense: 100,
    },
    Profile {
        name: "attack-v1",
        attack: 115,
        defense: 100,
    },
    Profile {
        name: "defense-v1",
        attack: 100,
        defense: 115,
    },
];
#[derive(Clone, Debug)]
pub struct Plan {
    pub seed: u64,
    pub opening: Vec<usize>,
    pub x: Profile,
    pub o: Profile,
    pub book_id: usize,
    pub transform: usize,
}
// Curated experimental three-ply book, offsets relative to H8. Not a solved opening book.
const BOOK: [[(i32, i32); 3]; 8] = [
    [(0, 0), (1, 0), (0, 1)],
    [(0, 0), (1, 1), (-1, 0)],
    [(0, 0), (2, 0), (1, 1)],
    [(0, 0), (0, 2), (-1, 1)],
    [(0, 0), (1, 0), (-1, 0)],
    [(0, 0), (2, 1), (-1, -1)],
    [(0, 0), (1, 1), (2, 0)],
    [(0, 0), (2, 2), (0, 1)],
];
pub fn mix(mut x: u64) -> u64 {
    x = x.wrapping_add(0x9e3779b97f4a7c15);
    x = (x ^ (x >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94d049bb133111eb);
    x ^ (x >> 31)
}
pub fn fresh_seed() -> u64 {
    use std::sync::atomic::{AtomicU64, Ordering};
    static SEQ: AtomicU64 = AtomicU64::new(0);
    mix((std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos() as u64)
        ^ SEQ.fetch_add(1, Ordering::Relaxed))
}
fn transform(mut x: i32, mut y: i32, t: usize) -> (i32, i32) {
    if t >= 4 {
        x = -x;
    }
    for _ in 0..t % 4 {
        (x, y) = (-y, x);
    }
    (x, y)
}
impl Plan {
    pub fn new(seed: u64, index: u64, r: Rule, nc: bool) -> Self {
        let pair = index / 2;
        let slot = (pair % 8) as usize;
        let book_id = (slot + (mix(seed) % 8) as usize) % 8;
        let transform_id = (mix(seed ^ pair) % 8) as usize;
        let shift = if nc {
            (1, 0)
        } else {
            (
                (mix(seed ^ pair ^ 11) % 5) as i32 - 2,
                (mix(seed ^ pair ^ 19) % 5) as i32 - 2,
            )
        };
        let mut b = [0; N * N];
        let mut opening = vec![];
        for (i, (x, y)) in BOOK[book_id].iter().copied().enumerate() {
            let (x, y) = transform(x + shift.0, y + shift.1, transform_id);
            let p = ((7 + y) as usize) * N + (7 + x) as usize;
            let s = (i % 2 + 1) as u8;
            if !engine::legal_for(&b, p, s, r, nc) {
                break;
            }
            b[p] = s;
            opening.push(p);
        }
        let a = (pair % 3) as usize;
        let c = (a + 1 + (pair / 3 % 2) as usize) % 3;
        let (x, o) = if index.is_multiple_of(2) {
            (PROFILES[a], PROFILES[c])
        } else {
            (PROFILES[c], PROFILES[a])
        };
        Self {
            seed: mix(seed ^ pair),
            opening,
            x,
            o,
            book_id,
            transform: transform_id,
        }
    }
    pub fn choose(&self, b: Board, s: u8, r: Rule, nc: bool, ply: usize) -> Option<usize> {
        self.choose_controlled(b, s, r, nc, ply, None)
    }
    pub fn choose_controlled(
        &self,
        b: Board,
        s: u8,
        r: Rule,
        nc: bool,
        ply: usize,
        control: Option<&engine::SearchControl<'_>>,
    ) -> Option<usize> {
        if control.is_some_and(|c| c.stopped()) {
            return None;
        }
        if let Some(&p) = self.opening.get(ply) {
            if engine::legal_for(&b, p, s, r, nc) {
                return Some(p);
            }
        }
        let profile = if s == 1 { self.x } else { self.o };
        engine::choose_controlled(
            b,
            s,
            3,
            r,
            nc,
            engine::SearchStyle {
                profile,
                seed: mix(self.seed ^ ply as u64),
            },
            control,
        )
    }
    pub fn from_metadata(v: &serde_json::Value) -> Option<Self> {
        if v["engine_version"].as_str()? != env!("CARGO_PKG_VERSION")
            || v["book_version"].as_str()? != "experimental-v1"
        {
            return None;
        }
        let profile = |key: &str, weights: &str| {
            let p = PROFILES
                .iter()
                .copied()
                .find(|p| Some(p.name) == v[key].as_str())?;
            if v[weights] != serde_json::json!([p.attack, p.defense]) {
                return None;
            }
            Some(p)
        };
        let opening: Vec<usize> = serde_json::from_value(v["opening"].clone()).ok()?;
        if opening.len() > 3 || opening.iter().any(|&p| p >= N * N) {
            return None;
        }
        let book_id = usize::try_from(v["book_id"].as_u64()?).ok()?;
        let transform = usize::try_from(v["transform"].as_u64()?).ok()?;
        if book_id >= 8 || transform >= 8 {
            return None;
        }
        Some(Self {
            seed: v["seed"].as_u64()?,
            opening,
            x: profile("x_profile", "x_weights")?,
            o: profile("o_profile", "o_weights")?,
            book_id,
            transform,
        })
    }
    pub fn metadata(&self) -> serde_json::Value {
        serde_json::json!({"seed":self.seed,"book_version":"experimental-v1","book_id":self.book_id,"transform":self.transform,"opening":self.opening,"x_profile":self.x.name,"o_profile":self.o.name,"x_weights":[self.x.attack,self.x.defense],"o_weights":[self.o.attack,self.o.defense],"engine_version":env!("CARGO_PKG_VERSION")})
    }
}
// Canonical move sequence under the eight board symmetries (exact sequence, not position equivalence).
pub fn canonical(moves: &[usize]) -> String {
    (0..8)
        .map(|t| {
            moves
                .iter()
                .map(|&p| {
                    let (x, y) = transform((p % N) as i32 - 7, (p / N) as i32 - 7, t);
                    format!("{:03}", ((y + 7) as usize) * N + (x + 7) as usize)
                })
                .collect::<Vec<_>>()
                .join("-")
        })
        .min()
        .unwrap_or_default()
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn legal_book() {
        for i in 0..100 {
            for r in [Rule::Free, Rule::Blocked, Rule::Renju, Rule::Exact] {
                for nc in [false, true] {
                    let p = Plan::new(42, i, r, nc);
                    assert_eq!(p.opening.len(), 3);
                    let mut b = [0; N * N];
                    for (j, &m) in p.opening.iter().enumerate() {
                        let s = (j % 2 + 1) as u8;
                        assert!(engine::legal_for(&b, m, s, r, nc));
                        b[m] = s;
                    }
                }
            }
        }
    }
    #[test]
    fn paired() {
        let a = Plan::new(42, 0, Rule::Free, false);
        let b = Plan::new(42, 1, Rule::Free, false);
        assert_eq!(a.opening, b.opening);
        assert_eq!(a.x.name, b.o.name);
        assert_eq!(a.o.name, b.x.name);
        assert_eq!(a.seed, b.seed);
    }
    #[test]
    fn symmetry() {
        assert_eq!(canonical(&[112, 113, 127]), canonical(&[112, 127, 111]));
    }
    #[test]
    fn varied() {
        let keys: std::collections::HashSet<_> = (0..100)
            .map(|i| canonical(&Plan::new(42, i, Rule::Free, false).opening))
            .collect();
        assert!(keys.len() > 8);
    }
}
