use std::rc::Rc;

use base64::engine::general_purpose::{STANDARD, STANDARD_NO_PAD};
use base64::Engine;
use mlua::{Lua, Result, String as LuaString, Table, Value};
use sha2::{Digest, Sha256};

use crate::json::{self, Markers};

pub(crate) fn table(lua: &Lua) -> Result<Table> {
    let markers = Rc::new(Markers {
        null: lua.create_table()?,
        array: lua.create_table()?,
    });
    let natives = lua.create_table()?;
    natives.set("null", markers.null.clone())?;
    natives.set("array_mt", markers.array.clone())?;

    let encode_markers = Rc::clone(&markers);
    natives.set(
        "json_encode",
        lua.create_function(move |_, value: Value| {
            let json = json::encode(&encode_markers, &value)?;
            Ok(json.to_string())
        })?,
    )?;

    natives.set(
        "json_decode",
        lua.create_function(move |lua, text: LuaString| {
            let parsed: serde_json::Value = serde_json::from_slice(&text.as_bytes())
                .map_err(|err| mlua::Error::runtime(format!("tern.json.decode: {err}")))?;
            json::decode(lua, &markers, &parsed)
        })?,
    )?;

    natives.set(
        "sha256",
        lua.create_function(|_, data: LuaString| {
            let digest = Sha256::digest(&*data.as_bytes());
            Ok(digest
                .iter()
                .map(|byte| format!("{byte:02x}"))
                .collect::<String>())
        })?,
    )?;

    natives.set(
        "base64_encode",
        lua.create_function(|_, bytes: LuaString| Ok(STANDARD.encode(&*bytes.as_bytes())))?,
    )?;

    natives.set(
        "base64_decode",
        lua.create_function(|lua, text: LuaString| {
            let normalized: Vec<u8> = text
                .as_bytes()
                .iter()
                .filter(|byte| !byte.is_ascii_whitespace() && **byte != b'=')
                .map(|byte| match byte {
                    b'-' => b'+',
                    b'_' => b'/',
                    other => *other,
                })
                .collect();
            let bytes = STANDARD_NO_PAD
                .decode(&normalized)
                .map_err(|err| mlua::Error::runtime(format!("tern.base64.decode: {err}")))?;
            lua.create_string(bytes)
        })?,
    )?;

    Ok(natives)
}
