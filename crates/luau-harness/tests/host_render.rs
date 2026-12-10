mod common;

use common::{host_with_helper, open_ready};

#[test]
fn render_applies_view_title_save_and_status() {
    let harness = host_with_helper();
    open_ready(&harness, 1);
    let summary: String = harness
        .eval(
            r#"
            local cx, state = __test.open(2)
            __test.reply({
                t = "render", pane = 2, title = "Inbox", save = { note = "b.md" },
                status = { state = "working", msg = "Scanning" },
                view = { main = { k = "col", c = { { k = "text", p = { spans = { { t = "hi" } } } } } } },
            })
            local def = __test.blocks.knowledge
            local status = cx.calls[1]
            return string.format("%s|%s|%s|%s|%s|%s", cx:kinds(), def.title(state), def.save(state).note,
                def.view(state, cx).main.c[1].p.spans[1].t, status[2], status[3].msg)
            "#,
        )
        .unwrap();
    assert_eq!(summary, "status,save,render|Inbox|b.md|hi|working|Scanning");
}

#[test]
fn render_without_view_keeps_it_and_empty_status_clears() {
    let harness = host_with_helper();
    let summary: String = harness
        .eval(
            r#"
            local cx, state = __test.open(1)
            __test.reply({ t = "render", pane = 1, view = { main = { k = "col", p = { key = "first" } } } })
            __test.reply({ t = "render", pane = 1, status = {} })
            __test.reply({ t = "render", pane = 1 })
            local def = __test.blocks.knowledge
            return string.format("%s|%s|%s", def.view(state, cx).main.p.key, cx:kinds(), tostring(cx.calls[2][2]))
            "#,
        )
        .unwrap();
    assert_eq!(summary, "first|render,status,render,render|nil");
}

#[test]
fn patches_update_props_and_nodes_in_place() {
    let harness = host_with_helper();
    let summary: String = harness
        .eval(
            r#"
            local cx, state = __test.open(1)
            __test.reply({ t = "render", pane = 1, view = { main = { k = "col", c = {
                { k = "el", p = { class = "kg-yaw-1" }, c = { { k = "el", p = { text = "a" } } } },
                { k = "text", p = { spans = { "x" } } },
            } } } })
            __test.reply({ t = "render", pane = 1, patch = {
                { at = { "main", 0 }, set = { class = "kg-yaw-2" } },
                { at = { "main", 1 }, node = { k = "badge", p = { text = "y" } } },
            } })
            local main = __test.blocks.knowledge.view(state, cx).main
            return main.c[1].p.class .. "|" .. main.c[1].c[1].p.text .. "|" .. main.c[2].k
            "#,
        )
        .unwrap();
    assert_eq!(summary, "kg-yaw-2|a|badge");
}

#[test]
fn a_patch_that_misses_asks_for_a_full_view() {
    let harness = host_with_helper();
    let summary: String = harness
        .eval(
            r#"
            __test.open(1)
            __test.reply({ t = "render", pane = 1, view = { main = { k = "col" } } })
            __test.reply({ t = "render", pane = 1, patch = { { at = { "main", 4 }, set = { key = "x" } } } })
            local out = {}
            for _, msg in __test.sent() do
                if msg.t == "resync" then
                    table.insert(out, msg.t .. ":" .. msg.pane)
                end
            end
            return table.concat(out, ",")
            "#,
        )
        .unwrap();
    assert_eq!(summary, "resync:1");
}

#[test]
fn patch_unset_removes_the_prop() {
    let harness = host_with_helper();
    let summary: String = harness
        .eval(
            r#"
            local cx, state = __test.open(1)
            __test.reply({ t = "render", pane = 1, view = { main = { k = "el", p = { class = "kg-a", title = "t" } } } })
            __test.reply({ t = "render", pane = 1, patch = { { at = { "main" }, unset = { "title" } } } })
            local p = __test.blocks.knowledge.view(state, cx).main.p
            return p.class .. "|" .. tostring(p.title)
            "#,
        )
        .unwrap();
    assert_eq!(summary, "kg-a|nil");
}

#[test]
fn blobs_are_stored_before_render_and_ids_substituted() {
    let harness = host_with_helper();
    let summary: String = harness
        .eval(
            r#"
            local cx, state = __test.open(1)
            local bytes = "<svg xmlns='http://www.w3.org/2000/svg'/>"
            local id = tern.sha256(bytes)
            __test.blob_ids[id] = "tern-id"
            local image = { k = "image", p = { blob = id, alt = "diagram" } }
            __test.reply({
                t = "render", pane = 1,
                blobs = { { id = id, mime = "image/svg+xml", data = tern.base64.encode(bytes) } },
                frames = { { "patch", { blob = id } } },
                view = { main = { k = "col", c = { image } } },
            })
            __test.reply({ t = "render", pane = 1, blobs = { { id = id, mime = "image/svg+xml", data = tern.base64.encode(bytes) } },
                view = { main = { k = "col", c = { image } } } })
            local def = __test.blocks.knowledge
            local frame = cx.calls[2][2][1][2]
            return string.format("%s|%s|%s|%s", cx:kinds(), cx.calls[1][2], frame.blob, def.view(state, cx).main.c[1].p.blob)
            "#,
        )
        .unwrap();
    assert_eq!(
        summary,
        "blob,frame,render,render|image/svg+xml|tern-id|tern-id"
    );
}

#[test]
fn bad_blob_is_skipped_without_breaking_the_render() {
    let harness = host_with_helper();
    let kinds: String = harness
        .eval(
            r#"
            local cx = __test.open(1)
            __test.reply({ t = "render", pane = 1, blobs = { { id = "x", mime = "image/png", data = "%%%" } } })
            return cx:kinds() .. "|" .. __test.logs[1].level
            "#,
        )
        .unwrap();
    assert_eq!(kinds, "render|warn");
}

#[test]
fn blob_whose_bytes_do_not_match_its_id_is_never_stored() {
    let harness = host_with_helper();
    let summary: String = harness
        .eval(
            r#"
            local cx = __test.open(1)
            local claimed = tern.sha256("expected")
            __test.reply({ t = "render", pane = 1,
                blobs = { { id = claimed, mime = "image/png", data = tern.base64.encode("forged") } } })
            return cx:kinds() .. "|" .. __test.logs[1].level
            "#,
        )
        .unwrap();
    assert_eq!(summary, "render|warn");
}
