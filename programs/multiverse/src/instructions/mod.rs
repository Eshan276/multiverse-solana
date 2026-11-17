//! Instruction contexts and handlers. Each handler loads accounts, checks the pause flag, calls the logic and
//! lets Anchor write the named accounts back (remaining accounts are written by `io::Remaining::store`).

pub mod accounts;
pub mod catalog;
pub mod admin;
pub mod events;
pub mod io;
pub mod lending;
pub mod orders;
pub mod pools;
pub mod router;

pub use accounts::*;
pub use catalog::*;
pub use admin::*;
pub use events::*;
pub use lending::*;
pub use orders::*;
pub use pools::*;
pub use router::*;
