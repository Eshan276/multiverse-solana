//! The app's read side. The app fetches the program's accounts (`getProgramAccounts`), loads them into an
//! [`Engine`] and asks it the NEAR view methods by name; the answers are the NEAR JSON shapes, computed with the
//! program's own logic so the numbers match what the program would do.

pub mod catalog;
pub mod snapshot;
pub mod views;

use serde_json::{Map, Value};
use wasm_bindgen::prelude::*;

pub use snapshot::Snapshot;

#[wasm_bindgen]
#[derive(Default)]
pub struct Engine {
    snap: Snapshot,
}

#[wasm_bindgen]
impl Engine {
    #[wasm_bindgen(constructor)]
    pub fn new() -> Engine {
        Engine::default()
    }

    /// Drops every account (before loading a fresh snapshot).
    pub fn clear(&mut self) {
        let now = self.snap.now;
        self.snap = Snapshot { now, ..Snapshot::default() };
    }

    /// Adds one account's data; returns whether it was one of the program's account kinds.
    pub fn add_account(&mut self, data: &[u8]) -> bool {
        self.snap.add(data)
    }

    /// The chain clock the views use (unix seconds).
    pub fn set_now(&mut self, now_sec: u64) {
        self.snap.now = now_sec;
    }

    /// Answers a view method; `args_json` is the NEAR args object. Errors are thrown as strings.
    pub fn view(&self, method: &str, args_json: &str) -> Result<String, JsValue> {
        self.view_json(method, args_json).map_err(|e| JsValue::from_str(&e))
    }
}

impl Engine {
    pub fn view_json(&self, method: &str, args_json: &str) -> Result<String, String> {
        let args: Map<String, Value> = if args_json.trim().is_empty() {
            Map::new()
        } else {
            serde_json::from_str(args_json).map_err(|e| format!("BadArguments({e})"))?
        };
        views::call(&self.snap, method, &args).map(|v| v.to_string())
    }

    pub fn snapshot(&self) -> &Snapshot {
        &self.snap
    }
}
