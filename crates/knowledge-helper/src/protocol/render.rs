use super::patch;
use super::server::Server;
use super::wire;
use crate::view;
use serde_json::{json, Value};

impl Server {
    pub(super) fn render_all(&mut self) {
        let panes: Vec<u64> = self.panes.keys().copied().collect();
        for pane in panes {
            self.render(pane, true);
        }
    }

    pub(super) fn render(&mut self, pane: u64, with_view: bool) {
        let built = self.with_app(pane, |app, env| {
            let view = with_view.then(|| {
                app.refresh_doc(env);
                if let Some(page) = env.page {
                    app.graph.publish(page, pane);
                }
                view::build(app, env)
            });
            (view, app.title(env.vault), app.save(), app.status())
        });
        let Some((view, title, save, status)) = built else {
            return;
        };
        self.commands(pane);

        let Some(app) = self.panes.get_mut(&pane) else {
            return;
        };
        let out = app.take_out();
        if view.is_none() && out.frames.is_empty() && out.effects.is_empty() && out.blobs.is_empty()
        {
            return;
        }
        let mut reply = json!({
            "t": "render",
            "pane": pane,
            "title": title,
            "save": save,
            "status": status,
            "frames": out.frames,
            "blobs": out.blobs,
            "effects": out.effects,
        });
        let sent = view.map(|view| {
            let previous = self.sent.get(&pane);
            let mut full_size = previous.map_or(0, |(_, size)| *size);
            match previous.map(|(before, _)| patch::diff(before, &view)) {
                Some(ops) if ops.is_empty() => {}
                Some(ops) if patch::worth_it(&ops, full_size) => reply["patch"] = Value::Array(ops),
                _ => {
                    full_size = patch::size(&view);
                    reply["view"] = view.clone();
                }
            }
            (view, full_size)
        });
        let size = patch::size(&reply);
        if size > wire::MAX_LINE {
            self.oversized(pane, reply, size - wire::MAX_LINE);
            return;
        }
        if let Some(sent) = sent {
            self.sent.insert(pane, sent);
        }
        self.send(reply);
    }

    fn oversized(&mut self, pane: u64, mut reply: Value, mut excess: usize) {
        let mut blobs = take_array(&mut reply["blobs"]);
        blobs.sort_by_key(|blob| std::cmp::Reverse(patch::size(blob)));
        let mut dropped = Vec::new();
        while excess > 0 && !blobs.is_empty() {
            let blob = blobs.remove(0);
            excess = excess.saturating_sub(patch::size(&blob));
            dropped.extend(blob["id"].as_str().map(str::to_string));
        }
        let Some(app) = self.panes.get_mut(&pane) else {
            return;
        };
        if dropped.is_empty() {
            if app.preview_too_large {
                let map = reply.as_object_mut().expect("render replies are objects");
                map.remove("view");
                map.remove("patch");
                self.send(wire::log(
                    "error",
                    "A view exceeded the 8 MiB line limit; only its effects were sent.",
                ));
                self.send(reply);
                return;
            }
            app.preview_too_large = true;
        }
        app.images.forget(&dropped);
        app.out.frames.extend(take_array(&mut reply["frames"]));
        app.out.effects.extend(take_array(&mut reply["effects"]));
        app.out.blobs.extend(blobs);
        self.render(pane, true);
    }
}

fn take_array(value: &mut Value) -> Vec<Value> {
    match value.take() {
        Value::Array(items) => items,
        _ => Vec::new(),
    }
}
