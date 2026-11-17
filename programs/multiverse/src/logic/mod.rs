//! The protocol's logic as plain functions over the account structs. The instructions load accounts, call these
//! and write back; the WASM view engine calls the same functions on a snapshot.

pub mod catalog;
pub mod core;
pub mod holdings;
pub mod lending;
pub mod oracle;
pub mod orders;
pub mod pools;
pub mod prices;
pub mod rootlp;
pub mod router;
