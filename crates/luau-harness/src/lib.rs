mod json;
mod natives;

use std::cell::RefCell;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use mlua::{FromLuaMulti, Lua, Result, Value};

const MOCK: &str = include_str!("mock.luau");
const FAKES: &str = include_str!("fakes.luau");

pub fn plugin_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../plugins/knowledge")
}

pub struct Harness {
    lua: Lua,
}

impl Harness {
    pub fn host() -> Result<Self> {
        Self::load("host", "host.luau")
    }

    pub fn window() -> Result<Self> {
        Self::load("window", "window.luau")
    }

    fn load(context: &str, entry: &str) -> Result<Self> {
        let lua = Lua::new();
        let dir = plugin_dir()
            .canonicalize()
            .map_err(|err| mlua::Error::runtime(format!("plugin dir: {err}")))?;

        lua.globals().set("__native", natives::table(&lua)?)?;
        lua.load(MOCK).set_name("@mock.luau").exec()?;
        lua.load(FAKES).set_name("@fakes.luau").exec()?;
        let tern: mlua::Table = lua.globals().get("tern")?;
        tern.set("context", context)?;
        tern.get::<mlua::Table>("plugin")?
            .set("dir", dir.to_string_lossy().as_ref())?;

        install_require(&lua, &dir)?;
        run_file(&lua, &dir.join(entry))?;
        Ok(Self { lua })
    }

    pub fn exec(&self, code: &str) -> Result<()> {
        self.lua.load(code).set_name("@test").exec()
    }

    pub fn eval<T: FromLuaMulti>(&self, code: &str) -> Result<T> {
        self.lua.load(code).set_name("@test").eval()
    }
}

fn run_file(lua: &Lua, path: &Path) -> Result<Value> {
    let source = std::fs::read_to_string(path)
        .map_err(|err| mlua::Error::runtime(format!("{}: {err}", path.display())))?;
    lua.load(source)
        .set_name(format!("@{}", path.display()))
        .eval()
}

fn install_require(lua: &Lua, root: &Path) -> Result<()> {
    let cache: Rc<RefCell<HashMap<PathBuf, Value>>> = Rc::default();
    let stack = Rc::new(RefCell::new(vec![root.to_path_buf()]));
    let root = root.to_path_buf();

    let require = lua.create_function(move |lua, spec: String| {
        if spec == "tern" {
            return lua.globals().get::<Value>("tern");
        }
        let base = stack
            .borrow()
            .last()
            .cloned()
            .unwrap_or_else(|| root.clone());
        let path = resolve(&base, &spec)?;
        if !path.starts_with(&root) {
            return Err(mlua::Error::runtime(format!(
                "require leaves the package: {spec}"
            )));
        }
        if let Some(module) = cache.borrow().get(&path) {
            return Ok(module.clone());
        }

        let dir = path.parent().unwrap_or(&root).to_path_buf();
        stack.borrow_mut().push(dir);
        let loaded = run_file(lua, &path);
        stack.borrow_mut().pop();

        let module = loaded?;
        cache.borrow_mut().insert(path, module.clone());
        Ok(module)
    })?;
    lua.globals().set("require", require)
}

fn resolve(base: &Path, spec: &str) -> Result<PathBuf> {
    let joined = base.join(spec);
    let candidates = [
        joined.with_extension("luau"),
        joined.with_extension("lua"),
        joined.join("init.luau"),
        joined.join("init.lua"),
    ];
    let found: Vec<_> = candidates.iter().filter(|path| path.is_file()).collect();
    match found.as_slice() {
        [one] => one
            .canonicalize()
            .map_err(|err| mlua::Error::runtime(format!("require {spec}: {err}"))),
        [] => Err(mlua::Error::runtime(format!("require {spec}: not found"))),
        _ => Err(mlua::Error::runtime(format!("require {spec}: ambiguous"))),
    }
}
