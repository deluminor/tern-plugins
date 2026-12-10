use super::state::{GraphEffect, GraphState};

impl GraphState {
    pub fn handle_action(&mut self, act: &str, value: &str) -> GraphEffect {
        match (act, value) {
            ("g.open", path) if !path.is_empty() => GraphEffect::Open(path.to_string()),
            ("g.neighborhood", _) => self.toggle_neighborhood(),
            _ => GraphEffect::None,
        }
    }

    pub fn handle_key(&mut self, name: &str) -> GraphEffect {
        match name {
            "n" => self.toggle_neighborhood(),
            "enter" => self
                .selected
                .clone()
                .map_or(GraphEffect::None, GraphEffect::Open),
            _ => GraphEffect::None,
        }
    }

    fn toggle_neighborhood(&mut self) -> GraphEffect {
        self.neighborhood = !self.neighborhood;
        GraphEffect::Reproject
    }
}
