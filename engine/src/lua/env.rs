use mlua::{Lua, Table, Value};
use crate::lua::Result;
use crate::lua::async_util::{create_async_sleep_fn, create_async_sleepnano_fn};
use std::collections::HashMap;
use std::sync::Arc;
use tokio::sync::RwLock;
use lazy_static::lazy_static;

type EnvSetupFn = Arc<dyn Fn(&Lua, &Table) -> Result<()> + Send + Sync>;

lazy_static! {
    static ref ENV_REGISTRY: RwLock<HashMap<String, EnvSetupFn>> = RwLock::new(HashMap::new());
}

pub async fn register_env_lib<F>(name: &str, setup_fn: F)
where
    F: Fn(&Lua, &Table) -> Result<()> + Send + Sync + 'static,
{
    let mut registry = ENV_REGISTRY.write().await;
    registry.insert(name.to_string(), Arc::new(setup_fn));
}

pub async fn remove_env_lib(name: &str) -> bool {
    let mut registry = ENV_REGISTRY.write().await;
    registry.remove(name).is_some()
}

pub async fn get_registered_libs() -> Vec<String> {
    let registry = ENV_REGISTRY.read().await;
    registry.keys().cloned().collect()
}

pub struct LuaEnv {
    env: Table,
}

impl LuaEnv {
    pub fn new(lua: &Lua) -> Result<Self> {
        let env = lua.create_table()?;
        Ok(Self { env })
    }
    
    pub async fn with_libs(lua: &Lua, allowed_libs: &[&str]) -> Result<Self> {
        let env = lua.create_table()?;
        
        let registry = ENV_REGISTRY.read().await;
        
        for lib_name in allowed_libs {
            match *lib_name {
                "math" => {
                    let math_table: Table = lua.globals().get("math")?;
                    env.set("math", math_table)?;
                },
                "table" => {
                    let table_table: Table = lua.globals().get("table")?;
                    env.set("table", table_table)?;
                },
                "string" => {
                    let string_table: Table = lua.globals().get("string")?;
                    env.set("string", string_table)?;
                },
                "coroutine" => {
                    let coroutine_table: Table = lua.globals().get("coroutine")?;
                    env.set("coroutine", coroutine_table)?;
                },
                "utf8" => {
                    let utf8_table: Table = lua.globals().get("utf8")?;
                    env.set("utf8", utf8_table)?;
                },
                "debug" => {
                    let debug_table: Table = lua.globals().get("debug")?;
                    env.set("debug", debug_table)?;
                },
                "os" => {
                    let os_table: Table = lua.globals().get("os")?;
                    env.set("os", os_table)?;
                },
                "task" => {
                    let task_table: Table = lua.create_table()?;
                    task_table.set("wait", create_async_sleep_fn(lua)?)?;
                    task_table.set("waitnano", create_async_sleepnano_fn(lua)?)?;
                    env.set("task", task_table)?;
                },
                _ => {
                    if let Some(setup_fn) = registry.get(*lib_name) {
                        setup_fn(lua, &env)?;
                    }
                }
            }
        }
        Ok(Self { env })
    }
    
    pub fn table(&self) -> &Table {
        &self.env
    }

    pub fn set<V: mlua::IntoLua>(&self, name: &str, value: V) -> Result<()> {
        self.env.set(name, value)
    }

    pub fn get<R: mlua::FromLua>(&self, name: &str) -> Result<R> {
        self.env.get(name)
    }

    pub fn execute(&self, lua: &Lua, code: &str) -> Result<Value> {
        let chunk = lua.load(code).set_environment(self.env.clone());
        chunk.eval()
    }
    
    pub async fn execute_async(&self, lua: &Lua, code: &str) -> Result<Value> {
        let chunk = lua.load(code).set_environment(self.env.clone());
        let func = chunk.into_function()?;
        let result = func.call_async(()).await?;
        Ok(result)
    }
    
    pub fn add_table(&self, lua: &Lua, name: &str) -> Result<Table> {
        let table = lua.create_table()?;
        self.env.set(name, table.clone())?;
        Ok(table)
    }
    
    pub fn add_function<F>(&self, lua: &Lua, name: &str, func: F) -> Result<()>
    where
        F: 'static + Send + Sync + Fn(&Lua, mlua::MultiValue) -> mlua::Result<mlua::MultiValue>,
    {
        self.env.set(name, lua.create_function(func)?)?;
        Ok(())
    }
    
    pub fn clear(&self, _lua: &Lua) -> Result<()> {
        let keys: Vec<Value> = self.env.pairs().collect::<Result<Vec<(Value, Value)>>>()?
            .into_iter().map(|(k, _)| k).collect();
            
        for key in keys {
            self.env.set(key, mlua::Nil)?;
        }
        
        Ok(())
    }
}
