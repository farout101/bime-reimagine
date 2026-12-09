//! Burmify: phonetic Burmese input method engine.
//!
//! Type Burmese the way it sounds, in Latin letters, and get Burmese script:
//!
//! ```
//! use burmify_core::Engine;
//! let engine = Engine::new();
//! let best = &engine.convert("mingalarpar", 5)[0];
//! assert_eq!(best.text, "မင်္ဂလာပါ");
//! ```
//!
//! * [`phonology`]: syllable tables shared by both conversion directions
//! * [`syllable`]: parsing romanized input and Burmese text into syllables
//! * [`dict`]: dictionary indexed by phonetic keys
//! * [`bigram`]: word-pair statistics for phrase and next-word ranking
//! * [`engine`]: lattice + beam search conversion, prediction, learning
//! * [`session`]: the keystroke-level IME state machine that frontends drive
//! * [`settings`]: the user settings file shared by all frontends
//! * [`paths`]: where settings and learned data live (and moving old folders)

pub mod bigram;
pub mod dict;
pub mod engine;
pub mod learn;
pub mod paths;
pub mod phonology;
pub mod session;
pub mod settings;
pub mod syllable;
pub mod userfiles;

pub use dict::Dictionary;
pub use engine::{Candidate, Change, Context, Engine, Segment, Source};
pub use session::{Config, Key, KeyResult, Purpose, Session};
pub use settings::{Settings, Theme, ToggleKey};
pub use userfiles::UserFiles;
