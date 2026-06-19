use mlua::{Lua, Value, Table, Error, UserData};
use crate::lua::{Result, runtime::LuaRuntime};
use std::sync::{Arc, Mutex as StdMutex};
/// Registers a global function in the selected lua runtime
pub fn register_function<F>(runtime: &LuaRuntime, name: &str, func: F) -> Result<()>
where
    F: 'static + Send + Sync + Fn(&Lua, mlua::MultiValue) -> mlua::Result<mlua::MultiValue>,
{
    let lua = runtime.lua();
    lua.globals().set(name, lua.create_function(func)?)
}
/// Converts a lua value to a rust `String`
pub fn value_to_string(value: &Value) -> String {
    match value {
        Value::Nil => "nil".to_string(),
        Value::Boolean(b) => b.to_string(),
        Value::Integer(i) => i.to_string(),
        Value::Number(n) => n.to_string(),
        Value::String(s) => format!("\"{}\"", s.to_str().map(|s| s.to_owned()).unwrap_or_else(|_| "<invalid utf-8>".to_owned())),
        Value::Table(_) => "[table]".to_string(),
        Value::Function(_) => "[function]".to_string(),
        Value::Thread(_) => "[thread]".to_string(),
        Value::UserData(_) => "[userdata]".to_string(),
        Value::Error(e) => format!("[error: {}]", e),
        _ => "[unknown]".to_string(),
    }
}
/// Creates a (blocking) shared state across threads
pub fn create_shared_state<T: 'static + Send>(initial: T) -> Arc<StdMutex<T>> {
    Arc::new(StdMutex::new(initial))
}
/// Creates a shared state across threads
pub fn create_shared_state_async<T: 'static + Send>(initial: T) -> Arc<tokio::sync::Mutex<T>> {
    Arc::new(tokio::sync::Mutex::new(initial))
}
/// Creates a lua table from various lua values
pub fn make_table(lua: &Lua, pairs: &[(&str, Value)]) -> Result<Table> {
    let table = lua.create_table()?;
    
    for (key, value) in pairs {
        table.set(*key, value.clone())?;
    }
    
    Ok(table)
}
/// Exports to lua
pub trait ExportToLua: UserData + Sized + Send where Self: 'static {
    fn export_to(self, lua: &Lua, name: &str) -> Result<()> {
        lua.globals().set(name, lua.create_userdata(self)?)
    }
}
/// Returns a `string` with a debug traceback
pub fn print_traceback(lua: &Lua, error: &Error) -> String {
    match lua.globals().get("debug.traceback") {
        Ok(traceback) => {
            let error_str = error.to_string();
            let traceback: mlua::Function = traceback;
            match traceback.call::<String>((error_str,)) {
                Ok(trace) => trace,
                Err(_) => error.to_string(),
            }
        },
        Err(_) => error.to_string(),
    }
}
/// Creates an empty global table, returns the table
pub fn create_global_table(lua: &Lua, name: &str) -> Result<Table> {
    let table = lua.create_table()?;
    lua.globals().set(name, table.clone())?;
    Ok(table)
}

pub fn set_global_nested(lua: &Lua, path: &str, value: Value) -> Result<()> {
    let parts: Vec<&str> = path.split('.').collect();
    
    if parts.len() == 1 {
        lua.globals().set(parts[0], value)?;
        return Ok(());
    }
    
    let mut current: Table = lua.globals();
    
    for (i, part) in parts.iter().enumerate() {
        if i == parts.len() - 1 {
            current.set(*part, value.clone())?;
        } else {
            if !current.contains_key(*part)? {
                let new_table = lua.create_table()?;
                current.set(*part, new_table.clone())?;
                current = new_table;
            } else {
                current = current.get(*part)?;
            }
        }
    }
    
    Ok(())
}
/// Converts a lua `integer` or `number` into a double precision float
pub fn get_number_from_lua(value: &Value) -> Option<f64> {
    match value {
        Value::Integer(i) => Some(*i as f64),
        Value::Number(n) => Some(*n),
        _ => None,
    }
}

pub fn cast_number<T: num_traits::NumCast>(value: f64) -> Option<T> {
    num_traits::cast(value)
}