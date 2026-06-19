use mlua::{Lua, Function, Value};
use crate::lua::{env::LuaEnv, Result};
use lazy_static::lazy_static;
use std::collections::HashMap;
use std::time::Instant;
use uuid::Uuid;
use crate::data::MAX_MEMORY;
use crate::lua::full_moon_utils::instrument::instrument_functions;
use crate::lua::timer_check::create_timer_function;
pub type ExecutionResult = Result<Value>;

#[derive(Debug, Clone)]
pub struct SandboxData {
    pub last_check_time: Instant,
    pub total_execution_time: f64,
}

impl Default for SandboxData {
    fn default() -> Self {
        Self {
            last_check_time: Instant::now(),
            total_execution_time: 0.0,
        }
    }
}

lazy_static! {
    pub static ref SANDBOX_DATA: std::sync::Mutex<HashMap<String, SandboxData>> = std::sync::Mutex::new(HashMap::new());
}

pub struct LuaRuntime {
    lua: Lua,
    env: LuaEnv,
    memory_limit: Option<usize>,
    timer_injection_enabled: bool,
}

impl LuaRuntime {
    /// Creates a new lua runtime
    pub fn new() -> Result<Self> {
        let lua = Lua::new();
        let env = LuaEnv::new(&lua)?;
        let runtime = Self { 
            lua, 
            env,
            memory_limit: Some(MAX_MEMORY),
            timer_injection_enabled: false,
        };
        runtime.initialize()?;
        Ok(runtime)
    }

    // New async constructor that uses with_libs
    /// Creates a new lua runtime with libraries
    pub async fn new_with_libs(libs: &[&str]) -> Result<Self> {
        let lua = Lua::new();
        let env = LuaEnv::with_libs(&lua, libs).await?;
        let runtime = Self {
            lua,
            env,
            memory_limit: Some(MAX_MEMORY),
            timer_injection_enabled: false,
        };
        runtime.initialize()?;
        Ok(runtime)
    }
    /// Initializes a lua runtime (sets a sandbox id, limits memory, and creates a timer)
    fn initialize(&self) -> Result<()> {
        let sandbox_id = Uuid::new_v4().to_string();
        self.lua.globals().set("__SANDBOX_ID", sandbox_id.clone())?;
        if let Some(limit) = self.memory_limit {
            self.lua.set_memory_limit(limit)?;
        } else {
            self.lua.set_memory_limit(0)?;
        }
        let timer_fn = create_timer_function(&self.lua)?;
        self.lua.globals().set("__TIMER__", timer_fn)?;
        let start_time = std::time::Instant::now();
        let os_table: mlua::Table = self.lua.globals().get("os")?;

        let clock_fn = self.lua.create_function(move |_, ()| {
            let mut sandbox_data = SANDBOX_DATA.lock().unwrap();
            let data = sandbox_data.entry(sandbox_id.clone()).or_insert_with(SandboxData::default);
            let elapsed = start_time.elapsed().as_secs_f64() + data.total_execution_time;
            Ok(elapsed)
        })?;
        os_table.set("clock", clock_fn)?;
        
        Ok(())
    }
    
    
    pub fn lua(&self) -> &Lua {
        &self.lua
    }
    
    pub fn env(&self) -> &LuaEnv {
        &self.env
    }
    
    pub fn env_mut(&mut self) -> &mut LuaEnv {
        &mut self.env
    }
    /// Runs lua code
    pub fn execute(&self, code: &str) -> ExecutionResult {
        let code = if self.timer_injection_enabled {
            self.inject_timer_calls(code)
        } else {
            code.to_string()
        };
        
        let chunk = self.lua.load(&code);
        chunk.eval()
    }
    /// Runs lua code in environment
    pub fn execute_in_env(&self, code: &str) -> ExecutionResult {
        if self.timer_injection_enabled {
            let instrumented_code = self.inject_timer_calls(code);
            self.env.execute(self.lua(), &instrumented_code)
        } else {
            self.env.execute(self.lua(), code)
        }
    }
    /// Runs lua bytecode (cannot inject timer)
    pub fn execute_bytecode(&self, bytecode: &[u8]) -> ExecutionResult {
        // Timer injection can't be applied to bytecode
        let chunk = self.lua.load(bytecode);
        chunk.eval()
    }
    /// Runs lua bytecode in environment (cannot inject timer)
    pub fn execute_bytecode_in_env(&self, bytecode: &[u8]) -> ExecutionResult {
        // Timer injection can't be applied to bytecode
        let chunk = self.lua.load(bytecode);
        let chunk = chunk.set_environment(self.env.table().clone());
        chunk.eval()
    }
    
    pub fn call_function<A, R>(&self, name: &str, args: A) -> Result<R>
    where
        A: mlua::IntoLuaMulti,
        R: mlua::FromLuaMulti,
    {
        let globals = self.lua.globals();
        let func: Function = globals.get(name)?;
        func.call(args)
    }
    
    pub fn set_global<V: mlua::IntoLua>(&self, name: &str, value: V) -> Result<()> {
        self.lua.globals().set(name, value)
    }
    
    pub fn get_global<R: mlua::FromLua>(&self, name: &str) -> Result<R> {
        self.lua.globals().get(name)
    }

    pub fn set_memory_limit(&mut self, limit: Option<usize>) -> Result<()> {
        self.memory_limit = limit;
        if let Some(limit) = limit {
            self.lua.set_memory_limit(limit)?;
        } else {
            self.lua.set_memory_limit(0)?;
        }
        Ok(())
    }
    pub fn memory_limit(&self) -> Option<usize> {
        self.memory_limit
    }
    pub fn memory_usage(&self) -> usize {
        self.lua.used_memory()
    }

    pub fn enable_timer_injection(&mut self, enabled: bool) {
        self.timer_injection_enabled = enabled;
    }
    
    pub fn is_timer_injection_enabled(&self) -> bool {
        self.timer_injection_enabled
    }
    
    fn inject_timer_calls(&self, code: &str) -> String {
        
        // Use full-moon to parse and instrument the Lua code
        match instrument_functions(code) {
            Ok(instrumented) => instrumented,
            Err(_) => {
                // womp womp
                code.to_string()
            }
        }
    }
}
