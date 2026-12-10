use mlua::{Lua, Result, Table, Value};
use serde_json::{Map, Number, Value as Json};

const MAX_SAFE_INTEGER: f64 = 9_007_199_254_740_992.0;

pub(crate) struct Markers {
    pub null: Table,
    pub array: Table,
}

pub(crate) fn encode(markers: &Markers, value: &Value) -> Result<Json> {
    Ok(match value {
        Value::Nil => Json::Null,
        Value::Boolean(flag) => Json::Bool(*flag),
        Value::Integer(int) => Json::from(*int),
        Value::Number(num) => number(*num)?,
        Value::String(text) => Json::String(text.to_string_lossy()),
        Value::Table(table) if table.to_pointer() == markers.null.to_pointer() => Json::Null,
        Value::Table(table) => encode_table(markers, table)?,
        other => {
            return Err(mlua::Error::runtime(format!(
                "tern.json.encode: cannot encode {}",
                other.type_name()
            )))
        }
    })
}

fn number(num: f64) -> Result<Json> {
    if num.fract() == 0.0 && num.abs() < MAX_SAFE_INTEGER {
        return Ok(Json::from(num as i64));
    }
    Number::from_f64(num)
        .map(Json::Number)
        .ok_or_else(|| mlua::Error::runtime("tern.json.encode: number is not finite"))
}

fn encode_table(markers: &Markers, table: &Table) -> Result<Json> {
    let tagged = table
        .metatable()
        .is_some_and(|meta| meta.to_pointer() == markers.array.to_pointer());
    let len = table.raw_len();
    let count = table.pairs::<Value, Value>().count();

    if tagged || (len > 0 && count == len) {
        let items = table
            .sequence_values::<Value>()
            .map(|item| encode(markers, &item?))
            .collect::<Result<Vec<_>>>()?;
        return Ok(Json::Array(items));
    }

    let mut object = Map::new();
    for pair in table.pairs::<Value, Value>() {
        let (key, item) = pair?;
        let key = match key {
            Value::String(text) => text.to_string_lossy(),
            Value::Integer(int) => int.to_string(),
            Value::Number(num) => num.to_string(),
            other => {
                return Err(mlua::Error::runtime(format!(
                    "tern.json.encode: bad key type {}",
                    other.type_name()
                )))
            }
        };
        object.insert(key, encode(markers, &item)?);
    }
    Ok(Json::Object(object))
}

pub(crate) fn decode(lua: &Lua, markers: &Markers, json: &Json) -> Result<Value> {
    Ok(match json {
        Json::Null => Value::Table(markers.null.clone()),
        Json::Bool(flag) => Value::Boolean(*flag),
        Json::Number(num) => Value::Number(num.as_f64().unwrap_or(f64::NAN)),
        Json::String(text) => Value::String(lua.create_string(text)?),
        Json::Array(items) => {
            let table = lua.create_table_with_capacity(items.len(), 0)?;
            for item in items {
                table.raw_push(decode(lua, markers, item)?)?;
            }
            table.set_metatable(Some(markers.array.clone()))?;
            Value::Table(table)
        }
        Json::Object(members) => {
            let table = lua.create_table_with_capacity(0, members.len())?;
            for (key, item) in members.iter().filter(|(_, item)| !item.is_null()) {
                table.raw_set(key.as_str(), decode(lua, markers, item)?)?;
            }
            Value::Table(table)
        }
    })
}
