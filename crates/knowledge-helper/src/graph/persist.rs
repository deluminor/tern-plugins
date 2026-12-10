use super::state::GraphState;
use serde_json::{json, Value};

impl GraphState {
    pub fn save(&self) -> Value {
        json!({ "neighborhood": self.neighborhood })
    }

    pub fn restore(&mut self, saved: &Value) {
        if let Some(neighborhood) = saved["neighborhood"].as_bool() {
            self.neighborhood = neighborhood;
        }
    }
}
