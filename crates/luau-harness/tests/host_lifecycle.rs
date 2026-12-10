mod common;

use common::{host_with_helper, open_ready};
use luau_harness::Harness;

#[test]
fn block_definition_uses_sans_font_and_native_editing() {
    let harness = Harness::host().unwrap();
    let shape: String = harness
        .eval(
            r#"
            local def = __test.blocks.knowledge
            return def.font .. "|" .. table.concat(def.features, ",") .. "|" .. type(def.key) .. type(def.event) .. type(def.resize)
            "#,
        )
        .unwrap();
    assert_eq!(shape, "sans|edit,undo|functionfunctionfunction");
}

#[test]
fn hello_precedes_open_with_geometry_saved_state_and_prefs() {
    let harness = host_with_helper();
    let summary: String = harness
        .eval(
            r#"
            __test.kv.root = "/vault"
            __test.kv.reduce_motion = true
            __test.open(7, { note = "a.md" })
            local sent = __test.sent()
            local open = sent[2]
            return string.format("%s|%d|%d|%d|%s|%s|%s|%s", __test.sent_types(), sent[1].protocol, open.pane,
                open.cols, open.root, tostring(open.reduceMotion), open.saved.note,
                table.concat(__test.child().argv, " "))
            "#,
        )
        .unwrap();
    let dir = luau_harness::plugin_dir().canonicalize().unwrap();
    let bin = format!("{}/bin/knowledge-helper", dir.display());
    assert_eq!(
        summary,
        format!("hello,open|1|7|100|/vault|true|a.md|{bin} --data ")
    );
}

#[test]
fn open_sends_explicit_nulls_when_nothing_is_stored() {
    let harness = host_with_helper();
    let line: String = harness
        .eval(r#"__test.open(1); return __test.child().stdin[2]"#)
        .unwrap();
    for field in ["\"root\":null", "\"saved\":null", "\"reduceMotion\":null"] {
        assert!(line.contains(field), "{field} missing in {line}");
    }
}

#[test]
fn panes_share_one_helper() {
    let harness = host_with_helper();
    open_ready(&harness, 1);
    let summary: String = harness
        .eval(r#"__test.open(2); return #__test.spawned .. "|" .. __test.sent_types()"#)
        .unwrap();
    assert_eq!(summary, "1|hello,open,open");
}

#[test]
fn key_is_forwarded_and_returns_exactly_false() {
    let harness = host_with_helper();
    open_ready(&harness, 3);
    let summary: String = harness
        .eval(
            r#"
            local _, state = __test.open(4)
            local result = __test.blocks.knowledge.key(state, { name = "j", text = "j", ctrl = false, alt = false, shift = false, meta = false }, nil)
            local sent = __test.sent()
            local last = sent[#sent]
            return tostring(result == false) .. "|" .. last.t .. "|" .. last.pane .. "|" .. last.key.name
            "#,
        )
        .unwrap();
    assert_eq!(summary, "true|key|4|j");
}

#[test]
fn reduce_motion_change_sends_prefs_once_before_the_input() {
    let harness = host_with_helper();
    let types: String = harness
        .eval(
            r#"
            local _, state = __test.open(1)
            local def = __test.blocks.knowledge
            __test.kv.reduce_motion = true
            def.resize(state, 80, 20, nil)
            def.event(state, { ev = "action", act = "kn.search" }, nil)
            local sent = __test.sent()
            return __test.sent_types() .. "|" .. tostring(sent[3].reduceMotion) .. "|" .. sent[4].cols
            "#,
        )
        .unwrap();
    assert_eq!(types, "hello,open,prefs,resize,event|true|80");
}

#[test]
fn missing_binary_shows_build_remedy_and_retry_spawns() {
    let harness = Harness::host().unwrap();
    let summary: String = harness
        .eval(
            r#"
            local cx, state = __test.open(1)
            local def = __test.blocks.knowledge
            local empty = def.view(state, cx).main.c[1]
            local before = #__test.spawned
            __test.files[tern.plugin.dir .. "/bin/knowledge-helper"] = true
            def.event(state, { ev = "action", act = empty.c[1].p.actions.click }, cx)
            return string.format("%s|%s|%d|%s", empty.p.title, empty.p.text, before, __test.sent_types())
            "#,
        )
        .unwrap();
    assert_eq!(
        summary,
        "Knowledge helper not found|Build the helper: scripts/build.sh|0|hello,open"
    );
}

#[test]
fn crash_shows_restart_view_and_restarts_with_growing_backoff() {
    let harness = host_with_helper();
    open_ready(&harness, 1);
    let summary: String = harness
        .eval(
            r#"
            __test.exit(101)
            local def = __test.blocks.knowledge
            local first = __test.timers[1].ms
            local cx = __test.cx(1)
            local empty = def.view({ pane = 1 }, cx).main.c[1]
            __test.fire_timers()
            local respawned = #__test.spawned .. ":" .. __test.sent_types()
            __test.exit(101)
            local second = __test.timers[1].ms
            return string.format("%s|%s|%d|%s|%d", empty.p.title, empty.c[1].p.actions.click, first, respawned, second)
            "#,
        )
        .unwrap();
    assert_eq!(
        summary,
        "Knowledge engine stopped|bridge.restart|500|2:hello,open|1000"
    );
}

#[test]
fn restart_action_respawns_now_and_cancels_the_pending_restart() {
    let harness = host_with_helper();
    open_ready(&harness, 1);
    let summary: String = harness
        .eval(
            r#"
            __test.exit(1)
            local pending = __test.timers[1]
            __test.blocks.knowledge.event({ pane = 1 }, { ev = "action", act = "bridge.restart" }, nil)
            return #__test.spawned .. "|" .. tostring(pending.cancelled)
            "#,
        )
        .unwrap();
    assert_eq!(summary, "2|true");
}

#[test]
fn unload_kills_the_helper_and_never_restarts_it() {
    let harness = host_with_helper();
    open_ready(&harness, 1);
    let summary: String = harness
        .eval(
            r#"
            __test.emit("unload", nil)
            local killed = __test.child().killed
            __test.exit(-1)
            return killed .. "|" .. #__test.timers .. "|" .. #__test.spawned
            "#,
        )
        .unwrap();
    assert_eq!(summary, "terminate|0|1");
}

#[test]
fn protocol_mismatch_stops_the_helper_with_a_rebuild_hint() {
    let harness = host_with_helper();
    let summary: String = harness
        .eval(
            r#"
            local cx, state = __test.open(1)
            __test.reply({ t = "ready", protocol = 2, version = "9" })
            local empty = __test.blocks.knowledge.view(state, cx).main.c[1]
            return tostring(__test.child().killed) .. "|" .. tostring(string.find(empty.p.text, "scripts/build.sh", 1, true) ~= nil)
            "#,
        )
        .unwrap();
    assert_eq!(summary, "terminate|true");
}

#[test]
fn helper_stderr_and_log_lines_reach_tern_log() {
    let harness = host_with_helper();
    open_ready(&harness, 1);
    let levels: String = harness
        .eval(
            r#"
            __test.child().opts.stderr("thread panicked")
            __test.reply({ t = "log", level = "error", msg = "scan failed" })
            __test.line("{not json")
            local out = {}
            for _, entry in __test.logs do
                table.insert(out, entry.level)
            end
            return table.concat(out, ",")
            "#,
        )
        .unwrap();
    assert_eq!(levels, "warn,error,warn");
}

#[test]
fn closed_panes_are_reported_on_the_next_helper_reply() {
    let harness = host_with_helper();
    open_ready(&harness, 1);
    let summary: String = harness
        .eval(
            r#"
            __test.open(2)
            __test.panes[2] = nil
            __test.reply({ t = "render", pane = 1, title = "Vault" })
            local sent = __test.sent()
            local last = sent[#sent]
            return last.t .. "|" .. last.pane
            "#,
        )
        .unwrap();
    assert_eq!(summary, "close|2");
}
