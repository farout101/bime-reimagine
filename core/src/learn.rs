//! What the engine learns from the user. It stays on the user's computer, is
//! capped in size, and fades over time:
//!
//! * **frequency decay**: a word's use count halves for every 90 days it isn't
//!   used, so old habits give way to new ones;
//! * **recency**: words used in the last few days get an extra bonus;
//! * **context**: word pairs and triples the user wrote, so a word is preferred
//!   after the words it usually follows *for this user*;
//! * **legacy app-specific usage**: counts used by engine callers that supply
//!   an app context. Desktop sessions use the shared vocabulary;
//! * **reading memory**: the last choice for an exact input (see `engine.rs`).
//!
//! Custom words (the user's own word list) live in the dictionary instead and
//! never fade. See `userfiles.rs` for the files.

use std::collections::HashMap;
use std::hash::Hash;

/// Hours after which an unused count has halved.
pub const HALF_LIFE_HOURS: f32 = 90.0 * 24.0;
/// Hours after which the recency bonus has halved.
pub const RECENT_HOURS: f32 = 3.0 * 24.0;
/// Size limits, so the learned-data file stays small (a few hundred KB at most).
pub const MAX_WORDS: usize = 20_000;
pub const MAX_PAIRS: usize = 20_000;
pub const MAX_TRIPLES: usize = 10_000;
pub const MAX_APPS: usize = 20;
pub const MAX_APP_WORDS: usize = 2_000;
/// Entries that have faded below this are dropped when saving (one use fades
/// this far after a little over a year).
pub const FORGOTTEN: f32 = 0.05;

/// How often, and when last, something was used.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Usage {
    pub count: f32,
    /// Hours since 1970 at the last use.
    pub hour: u32,
}

impl Usage {
    pub fn new(now: u32) -> Usage {
        Usage {
            count: 0.0,
            hour: now,
        }
    }

    /// The count after fading from the last use until `now`.
    pub fn decayed(&self, now: u32) -> f32 {
        let age = now.saturating_sub(self.hour) as f32;
        self.count * 0.5f32.powf(age / HALF_LIFE_HOURS)
    }

    /// 1 right after use, halving every `RECENT_HOURS`.
    pub fn recency(&self, now: u32) -> f32 {
        let age = now.saturating_sub(self.hour) as f32;
        0.5f32.powf(age / RECENT_HOURS)
    }

    /// One more use at `now`.
    pub fn bump(&mut self, now: u32) {
        self.add(
            Usage {
                count: 1.0,
                hour: now,
            },
            now,
        );
    }

    /// Combine with `other` (e.g. imported from another computer).
    pub fn add(&mut self, other: Usage, now: u32) {
        let now = now.max(self.hour).max(other.hour);
        self.count = self.decayed(now) + other.decayed(now);
        self.hour = now;
    }
}

/// Hours since 1970: the learning clock. `None` where there is no system
/// clock (WebAssembly; the web editor sets the time itself).
pub fn hours_now() -> Option<u32> {
    #[cfg(target_arch = "wasm32")]
    {
        None
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .ok()
            .map(|d| (d.as_secs() / 3600) as u32)
    }
}

/// The entries worth keeping: not yet forgotten, at most `max`, strongest first.
pub fn strongest<K: Clone + Eq + Hash>(
    map: &HashMap<K, Usage>,
    max: usize,
    now: u32,
) -> Vec<(K, Usage)> {
    let mut rows: Vec<(K, Usage, f32)> = map
        .iter()
        .map(|(k, u)| (k.clone(), *u, u.decayed(now)))
        .filter(|(_, _, d)| *d >= FORGOTTEN)
        .collect();
    rows.sort_by(|a, b| b.2.total_cmp(&a.2));
    rows.truncate(max);
    rows.into_iter().map(|(k, u, _)| (k, u)).collect()
}

/// Drop forgotten entries and keep at most `max` (in memory).
pub fn prune<K: Clone + Eq + Hash>(map: &mut HashMap<K, Usage>, max: usize, now: u32) {
    if map.len() > max * 5 / 4 {
        *map = strongest(map, max, now).into_iter().collect();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_fade_and_recency_falls() {
        let mut u = Usage::new(1000);
        u.bump(1000);
        u.bump(1000);
        assert_eq!(u.decayed(1000), 2.0);
        let later = 1000 + HALF_LIFE_HOURS as u32;
        assert!((u.decayed(later) - 1.0).abs() < 1e-3);
        assert!((u.recency(1000 + RECENT_HOURS as u32) - 0.5).abs() < 1e-3);
        u.bump(later);
        assert!((u.count - 2.0).abs() < 1e-3);
        assert_eq!(u.hour, later);
    }

    #[test]
    fn strongest_drops_forgotten_and_caps() {
        let now = 100_000;
        let mut m = HashMap::new();
        m.insert(
            "old",
            Usage {
                count: 1.0,
                hour: 0,
            },
        );
        m.insert(
            "a",
            Usage {
                count: 3.0,
                hour: now,
            },
        );
        m.insert(
            "b",
            Usage {
                count: 2.0,
                hour: now,
            },
        );
        m.insert(
            "c",
            Usage {
                count: 1.0,
                hour: now,
            },
        );
        let keep: Vec<_> = strongest(&m, 2, now).into_iter().map(|(k, _)| k).collect();
        assert_eq!(keep, vec!["a", "b"]);
    }
}
