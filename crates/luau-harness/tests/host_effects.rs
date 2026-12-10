mod common;

use common::{host_with_helper, open_ready};

#[test]
fn frames_then_effects_then_render() {
    let harness = host_with_helper();
    let summary: String = harness
        .eval(
            r#"
            local cx = __test.open(1)
            __test.reply({
                t = "render", pane = 1,
                frames = { { "focus", "main.editor" } },
                effects = {
                    { t = "toast", level = "success", text = "Saved" },
                    { t = "open", target = "https://example.com" },
                    { t = "copy", text = "[[Note]]" },
                },
            })
            return cx:kinds() .. "|" .. cx.calls[1][2][1][2]
            "#,
        )
        .unwrap();
    assert_eq!(summary, "frame,toast,open,copy,render|main.editor");
}

#[test]
fn kv_effect_writes_only_the_root_key() {
    let harness = host_with_helper();
    let summary: String = harness
        .eval(
            r#"
            __test.kv.reduce_motion = false
            __test.open(1)
            __test.reply({ t = "render", pane = 1, effects = {
                { t = "kv", key = "root", value = "/vault" },
                { t = "kv", key = "reduce_motion", value = true },
                { t = "kv", key = "token", value = "secret" },
            } })
            local first = __test.kv.root
            __test.reply({ t = "render", pane = 1, effects = { { t = "kv", key = "root", value = tern.json.null } } })
            return string.format("%s|%s|%s|%s", first, tostring(__test.kv.reduce_motion), tostring(__test.kv.token), tostring(__test.kv.root))
            "#,
        )
        .unwrap();
    assert_eq!(summary, "/vault|false|nil|nil");
}

#[test]
fn timer_effect_fires_only_for_live_panes() {
    let harness = host_with_helper();
    open_ready(&harness, 1);
    let summary: String = harness
        .eval(
            r#"
            __test.open(2)
            for _, pane in { 1, 2 } do
                __test.reply({ t = "render", pane = pane, effects = { { t = "timer", token = "tick" .. pane, ms = 250 } } })
            end
            local ms = __test.timers[1].ms
            __test.panes[2] = nil
            __test.fire_timers()
            local out = {}
            for _, msg in __test.sent() do
                if msg.t == "timer" or msg.t == "close" then
                    table.insert(out, msg.t .. ":" .. msg.pane .. ":" .. tostring(msg.token))
                end
            end
            return ms .. "|" .. table.concat(out, ",")
            "#,
        )
        .unwrap();
    assert_eq!(summary, "250|close:2:nil,timer:1:tick1");
}

#[test]
fn timer_armed_before_a_restart_never_reaches_the_new_helper() {
    let harness = host_with_helper();
    open_ready(&harness, 1);
    let summary: String = harness
        .eval(
            r#"
            __test.reply({ t = "render", pane = 1, effects = { { t = "timer", token = "rotate", ms = 250 } } })
            local rotate = __test.timers[1]
            __test.exit(1)
            __test.blocks.knowledge.event({ pane = 1 }, { ev = "action", act = "bridge.restart" }, nil)
            __test.fire_timers()
            return tostring(rotate.cancelled) .. "|" .. __test.sent_types()
            "#,
        )
        .unwrap();
    assert_eq!(summary, "true|hello,open");
}

#[test]
fn a_marked_key_run_becomes_one_graph_action_and_never_reaches_the_helper_as_keys() {
    let harness = host_with_helper();
    let summary: String = harness
        .eval(
            r#"
            local cx, entry = __test.open(1)
            __test.reply({ t = "ready", protocol = 1, version = "0.1.0" })
            local child = __test.child()
            local before = #__test.sent(child)
            local consumed = 0
            for _, code in utf8.codes("\u{E000}open?p=%D0%94%20a.md\u{E001}") do
                local char = utf8.char(code)
                if __test.blocks.knowledge.key(entry, { name = char, text = char }, cx) then
                    consumed += 1
                end
            end
            local sent = __test.sent(child)
            local event = sent[#sent]
            return string.format("%d|%d|%s|%s|%s", consumed, #sent - before, event.t, event.ev.act, event.ev.value)
            "#,
        )
        .unwrap();
    assert_eq!(summary, "22|1|event|g.open|Д a.md");
}

#[test]
fn a_run_without_its_stop_mark_ends_at_the_first_ordinary_key() {
    let harness = host_with_helper();
    let summary: String = harness
        .eval(
            r#"
            local cx, entry = __test.open(1)
            __test.reply({ t = "ready", protocol = 1, version = "0.1.0" })
            local key = __test.blocks.knowledge.key
            local started = key(entry, { name = "", text = "\u{E000}" }, cx)
            local payload = key(entry, { name = "o", text = "o" }, cx)
            local enter = key(entry, { name = "enter" }, cx)
            local sent = __test.sent(__test.child())
            local last = sent[#sent]
            return string.format("%s|%s|%s|%s|%s", tostring(started), tostring(payload), tostring(enter),
                last.t, last.key.name)
            "#,
        )
        .unwrap();
    assert_eq!(summary, "true|true|false|key|enter");
}
