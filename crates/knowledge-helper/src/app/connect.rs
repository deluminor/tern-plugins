use super::{App, Cmd, Env, Overlay, Pending, Region};

impl App {
    pub fn hero_visible(&self, env: &Env) -> bool {
        self.overlay == Some(Overlay::Switch) || matches!(env.vault.conn, super::Conn::Empty)
    }

    pub fn connect(&mut self) {
        let path = self.hero.text.trim().to_string();
        if path.is_empty() {
            self.hero_error = Some("Enter a vault folder path or choose one.".into());
            return;
        }
        self.hero_error = None;
        self.out.cmds.push(Cmd::Connect(path));
    }

    pub fn choose(&mut self) {
        if !self.choosing {
            self.choosing = true;
            self.out.cmds.push(Cmd::Choose);
        }
    }

    pub fn chosen(&mut self, result: Result<Option<String>, String>) {
        self.choosing = false;
        match result {
            Ok(Some(path)) => {
                self.hero.set(&path);
                self.connect();
            }
            Ok(None) => {}
            Err(error) => self.hero_error = Some(error),
        }
    }

    pub fn connect_failed(&mut self, reason: String) {
        self.hero_error = Some(reason);
    }

    pub fn connected(&mut self) {
        self.overlay = None;
        self.hero_error = None;
        self.hero.set("");
        self.focus = Region::Tree;
    }

    pub fn request(&mut self, pending: Pending, env: &Env) {
        if self.dirty_count() + env.dirty_elsewhere > 0 {
            self.overlay = Some(Overlay::Confirm(pending));
            self.editing = false;
            return;
        }
        self.proceed(pending);
    }

    pub fn confirm(&mut self) {
        if let Some(Overlay::Confirm(pending)) = self.overlay {
            self.overlay = None;
            self.proceed(pending);
        }
    }

    pub fn cancel_overlay(&mut self) -> bool {
        let open = self.overlay.take().is_some();
        if open {
            self.hero_error = None;
            self.focus_node(None);
        }
        open
    }

    fn proceed(&mut self, pending: Pending) {
        match pending {
            Pending::Disconnect => self.out.cmds.push(Cmd::Disconnect),
            Pending::Switch => {
                self.overlay = Some(Overlay::Switch);
                self.hero.set("");
                self.hero_error = None;
                self.editing = false;
                self.focus_node(Some(crate::view::ids::SWITCH_ROOT));
            }
        }
    }

    pub fn retry(&mut self) {
        self.out.cmds.push(Cmd::Retry);
    }
}
