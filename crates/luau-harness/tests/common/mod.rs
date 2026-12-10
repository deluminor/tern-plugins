use luau_harness::Harness;

pub fn host_with_helper() -> Harness {
    let harness = Harness::host().expect("host.luau loads");
    harness
        .exec(r#"__test.files[tern.plugin.dir .. "/bin/knowledge-helper"] = true"#)
        .expect("mark helper present");
    harness
}

pub fn open_ready(harness: &Harness, pane: u32) {
    harness
        .exec(&format!(
            r#"__test.open({pane}); __test.reply({{ t = "ready", protocol = 1, version = "0.1.0" }})"#
        ))
        .expect("open pane");
}
