use luau_harness::Harness;

#[test]
fn palette_command_opens_the_block_in_a_new_tab_without_overrides() {
    let harness = Harness::window().unwrap();
    let summary: String = harness
        .eval(
            r#"
            local command = __test.commands[1]
            command.run(__test.window_cx())
            return string.format("%d|%s|%s|%s|%d|%d", #__test.commands, command.id, command.keys[1],
                __test.tabs[1].block, #__test.overrides, #__test.toasts)
            "#,
        )
        .unwrap();
    assert_eq!(summary, "1|open|cmd+alt+k|knowledge.knowledge|0|0");
}

#[test]
fn palette_command_toasts_when_the_block_cannot_open() {
    let harness = Harness::window().unwrap();
    let level: String = harness
        .eval(
            r#"
            __test.new_tab_result = nil
            __test.commands[1].run(__test.window_cx())
            return __test.toasts[1].level
            "#,
        )
        .unwrap();
    assert_eq!(level, "error");
}

#[test]
fn reduce_motion_mode_is_mirrored_into_kv() {
    let harness = Harness::window().unwrap();
    let summary: String = harness
        .eval(
            r#"
            local cx = __test.window_cx()
            local out = {}
            for _, mode in { "on", "off", "system" } do
                __test.settings = { theme = "dark", reduce_motion = mode }
                __test.emit(if mode == "on" then "window_start" else "focus", if mode == "on" then cx else {}, cx)
                table.insert(out, tostring(__test.kv.reduce_motion))
            end
            return table.concat(out, ",")
            "#,
        )
        .unwrap();
    assert_eq!(summary, "true,false,nil");
}

#[test]
fn nested_boolean_preference_is_found_and_mirrored() {
    let harness = Harness::window().unwrap();
    let value: bool = harness
        .eval(
            r#"
            __test.settings = { ["accessibility.reduce_motion"] = true }
            __test.emit("window_start", __test.window_cx())
            return __test.kv.reduce_motion
            "#,
        )
        .unwrap();
    assert!(value);
}

#[test]
fn absent_preference_clears_a_stale_kv_value() {
    let harness = Harness::window().unwrap();
    let value: Option<bool> = harness
        .eval(
            r#"
            __test.kv.reduce_motion = true
            __test.settings = { theme = "dark" }
            __test.emit("window_start", __test.window_cx())
            return __test.kv.reduce_motion
            "#,
        )
        .unwrap();
    assert_eq!(value, None);
}

#[test]
fn graph_links_are_typed_into_their_knowledge_pane_only() {
    let harness = Harness::window().unwrap();
    let summary: String = harness
        .eval(
            r#"
            __test.pane_info[7] = { pane = 7, block = "knowledge.knowledge" }
            __test.pane_info[8] = { pane = 8, kind = "terminal" }
            local route, cx = __test.routes[1], __test.window_cx()
            local out = {}
            for _, case in {
                { url = "tern-knowledge:open?p=a%20b.md", pane = 7 },
                { url = "tern-knowledge:open?p=x", pane = 8 },
                { url = "tern-knowledge:open?p=bad\rkey", pane = 7 },
                { url = "https://example.com", pane = 7 },
            } do
                local decision = route({ url = case.url, pane = case.pane, mods = {} }, cx)
                table.insert(out, if decision then tostring(decision.handled) else "pass")
            end
            local typed = __test.runs[1].text
            return table.concat(out, ",") .. "|" .. #__test.runs .. "|" .. __test.runs[1].pane .. "|"
                .. tostring(typed == "\u{E000}open?p=a%20b.md\u{E001}")
            "#,
        )
        .unwrap();
    assert_eq!(summary, "true,true,pass,pass|1|7|true");
}
