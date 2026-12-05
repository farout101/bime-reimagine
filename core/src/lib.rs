//! Burmese phonetic input method engine.
//!
//! Type Burmese the way it sounds, in Latin letters, and get Burmese script:
//!
//! ```
//! use burmese_ime_core::Engine;
//! let engine = Engine::new();
//! let best = &engine.convert("mingalarpar", 5)[0];
//! assert_eq!(best.text, "မင်္ဂလာပါ");
//! ```
//!
//! * [`phonology`]: syllable tables shared by both conversion directions
//! * [`syllable`]: parsing romanized input and Burmese text into syllables
//! * [`dict`]: dictionary indexed by phonetic keys
//! * [`engine`]: lattice + beam search conversion, prediction, learning
//! * [`session`]: the keystroke-level IME state machine that frontends drive

pub mod dict;
pub mod engine;
pub mod phonology;
pub mod session;
pub mod syllable;

pub use dict::Dictionary;
pub use engine::{Candidate, Engine, Segment, Source};
pub use session::{Config, Key, KeyResult, Purpose, Session};
