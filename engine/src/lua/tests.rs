use super::*;
use mlua::prelude::*;
use mlua::Table;
use mlua::Value;

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn test_runtime_creation() -> Result<()> {
        let runtime = new_runtime()?;
        assert!(runtime.lua().globals().get::<Table>("_G").is_ok());
        Ok(())
    }

    #[test]
    fn test_execute_code() -> Result<()> {
        let runtime = new_runtime()?;
        let result = runtime.execute("return 42")?;
        assert_eq!(result.as_i64(), Some(42));
        Ok(())
    }

    #[test]
    fn test_environment_execution() -> Result<()> {
        let runtime = new_runtime()?;
        runtime.env().set("x", 10)?;

        let result = runtime.execute_in_env("return x + 5")?;
        assert_eq!(result.as_i64(), Some(15));
        Ok(())
    }

    #[test]
    fn test_table_creation() -> Result<()> {
        let runtime = new_runtime()?;

        let map_table = runtime.lua().create_table()?;
        map_table.set(1, "one")?;
        map_table.set("two", 2)?;

        runtime.lua().globals().set("map_table", map_table)?;

        let result = runtime.execute("return map_table.two")?;
        assert_eq!(result.as_i64(), Some(2));

        Ok(())
    }

    #[test]
    fn test_function_registration() -> Result<()> {
        let runtime = new_runtime()?;

        util::register_function(&runtime, "add", |_, args: LuaMultiValue| {
            let values: Vec<LuaValue> = args.into_iter().collect();
            if values.len() != 2 {
                return Err(LuaError::RuntimeError("add requires two arguments".into()));
            }

            let a = values[0].as_i64().unwrap_or(0);
            let b = values[1].as_i64().unwrap_or(0);

            Ok(LuaMultiValue::from_vec(vec![LuaValue::Integer((a + b) as i32)]))
        })?;

        let result = runtime.execute("return add(5, 3)")?;
        assert_eq!(result.as_i64(), Some(8));

        Ok(())
    }

    #[test]
    fn test_shared_state() -> Result<()> {
        let runtime = new_runtime()?;
        let counter = util::create_shared_state(0);

        let counter_clone = counter.clone();
        util::register_function(&runtime, "increment", move |_, _: LuaMultiValue| {
            let mut guard = counter_clone.lock().unwrap();
            *guard += 1;
            Ok(LuaMultiValue::from_vec(vec![LuaValue::Integer(*guard)]))
        })?;

        runtime.execute("increment()")?;
        runtime.execute("increment()")?;
        let result = runtime.execute("return increment()")?;

        assert_eq!(result.as_i64(), Some(3));
        assert_eq!(*counter.lock().unwrap(), 3);

        Ok(())
    }

    #[test]
    fn test_error_handling() -> Result<()> {
        let runtime = new_runtime()?;
        let result = runtime.execute("error('test error')");

        assert!(result.is_err());
        if let Err(err) = result {
            let error_string = err.to_string();
            assert!(error_string.contains("test error"));
        }

        Ok(())
    }

    #[test]
    fn test_custom_env_table() -> Result<()> {
        let runtime = new_runtime()?;
        let env = runtime.env();

        let custom_table = env.add_table(runtime.lua(), "game")?;
        custom_table.set("level", 1)?;
        custom_table.set("player_name", "hero")?;

        let result = runtime.execute_in_env("return game.player_name .. ' at level ' .. game.level")?;
        assert_eq!(result.as_str().unwrap(), "hero at level 1");

        Ok(())
    }

    #[test]
    fn test_global_management() -> Result<()> {
        let runtime = new_runtime()?;
        let lua = runtime.lua();

        let map_table = lua.create_table()?;
        map_table.set(1, "one")?;
        map_table.set("two", 2)?;

        lua.globals().set("map_table", map_table)?;

        runtime.execute("count = 0; for _,_ in pairs(map_table) do count = count + 1 end")?;
        let count: i64 = runtime.get_global("count")?;

        assert_eq!(count, 2);
        Ok(())
    }

    #[test]
    fn test_nested_globals() -> Result<()> {
        let runtime = new_runtime()?;
        let lua = runtime.lua();

        util::set_global_nested(lua, "game.player.stats.health", mlua::Value::Integer(100))?;
        util::set_global_nested(lua, "game.player.stats.mana", mlua::Value::Integer(50))?;

        let result = runtime.execute("return game.player.stats.health + game.player.stats.mana")?;
        assert_eq!(result.as_i64(), Some(150));

        Ok(())
    }

    #[test]
    fn test_get_number_from_lua() -> Result<()> {
        let runtime = new_runtime()?;
        let lua = runtime.lua();

        lua.globals().set("int_val", 42)?;
        lua.globals().set("float_val", 3.14)?;
        lua.globals().set("string_val", "hello")?;

        let int_value: Value = lua.globals().get("int_val")?;
        let float_value: Value = lua.globals().get("float_val")?;
        let string_value: Value = lua.globals().get("string_val")?;

        assert_eq!(util::get_number_from_lua(&int_value), Some(42.0));
        assert_eq!(util::get_number_from_lua(&float_value), Some(3.14));
        assert_eq!(util::get_number_from_lua(&string_value), None);

        Ok(())
    }

    #[test]
    fn test_cast_number() -> Result<()> {
        assert_eq!(util::cast_number::<i32>(42.0), Some(42));
        assert_eq!(util::cast_number::<f64>(3.14), Some(3.14));
        assert_eq!(util::cast_number::<u32>(100.0), Some(100));
        assert_eq!(util::cast_number::<i32>(3.14), Some(3));
        assert_eq!(util::cast_number::<u8>(255.0), Some(255));
        assert_eq!(util::cast_number::<u8>(256.0), None);

        Ok(())
    }

    #[test]
    fn test_memory_limit() -> Result<()> {
        let mut runtime = new_runtime()?;
        let limit: usize = 1024 * 512; // 512KB
        runtime.set_memory_limit(Some(limit))?;

        let memory_limit = runtime.memory_limit().unwrap();
        assert_eq!(memory_limit, limit);

        let script = "
            local a = {}
            for i = 1, 1000000 do
                a[i] = string.rep('x'..i, 10)
            end
        ";

        let result = runtime.execute(script);
        assert!(result.is_err());

        runtime.set_memory_limit(None)?;
        let result = runtime.execute(script);
        assert!(result.is_ok());

        Ok(())
    }

    #[tokio::test]
    async fn test_async_sleep() -> Result<()> {
        let runtime = new_runtime_async().await?;
        let lua = runtime.lua();
        // Create a temporary environment with the task library
        let env = LuaEnv::with_libs(lua, &["task"]).await?;

        let now = tokio::time::Instant::now();
        let result = env.execute_async(lua, "task.wait(0.1)").await;
        if result.is_ok() {
            let elapsed = now.elapsed();
            assert!(elapsed >= Duration::from_millis(99));
        } else {
            panic!("Lua async sleep failed");
        }
        Ok(())
    }

    #[test]
    fn test_custom_env_lib() -> Result<()> {
        let rt = tokio::runtime::Runtime::new().unwrap();
        rt.block_on(async {
            register_env_lib("custom", |lua, env| {
                let custom_table = lua.create_table()?;
                custom_table.set("version", "1.0")?;
                custom_table.set("name", "CustomLib")?;
                env.set("custom", custom_table)?;
                Ok(())
            }).await;
        });

        let runtime = new_runtime()?;

        // Create temporary environment with custom lib
        let env = LuaEnv::new(runtime.lua())?;
        let custom_table = runtime.lua().create_table()?;
        custom_table.set("version", "1.0")?;
        custom_table.set("name", "CustomLib")?;
        env.set("custom", custom_table)?;

        let result = env.execute(runtime.lua(), "return custom.name .. ' ' .. custom.version")?;
        assert_eq!(result.as_str().unwrap(), "CustomLib 1.0");

        Ok(())
    }

    #[tokio::test]
    async fn test_env_registry_async() -> Result<()> {
        register_env_lib("test_lib", |lua, env| {
            let test_table = lua.create_table()?;
            test_table.set("value", 42)?;
            env.set("test_lib", test_table)?;
            Ok(())
        }).await;

        let libs = get_registered_libs().await;
        assert!(libs.contains(&"test_lib".to_string()));

        let runtime = new_runtime_async().await?;
        let env = LuaEnv::with_libs(runtime.lua(), &["test_lib"]).await?;

        let result = env.execute(runtime.lua(), "return test_lib.value")?;
        assert_eq!(result.as_i64().unwrap(), 42);

        assert!(remove_env_lib("test_lib").await);
        let libs_after = get_registered_libs().await;
        assert!(!libs_after.contains(&"test_lib".to_string()));

        Ok(())
    }
    #[tokio::test]
    async fn test_timing_func_exist() -> Result<()> {
        let runtime = new_runtime_async().await?;
        let lua = runtime.lua();
        let globals = lua.globals();
        let _timer_fn: LuaFunction = match globals.get("__TIMER__") {
            Ok(func) => func,
            Err(e) => {
                panic!("__TIMER__ not found or not a function: {:?}", e);
            }
        };
        Ok(())
    }

    #[tokio::test]
    async fn test_timer_injection() -> Result<()> {
        let mut runtime = new_runtime()?;

        // Test with timer injection disabled (default)
        let result = runtime.execute("
            local sum = 0
            for i = 1, 10 do
                sum = sum + i
            end
            return sum
        ")?;
        assert_eq!(result.as_i64(), Some(55));

        // Enable timer injection
        runtime.enable_timer_injection(true);
        assert!(runtime.is_timer_injection_enabled());

        // Execute the same code with timer injection
        let result = runtime.execute("
            local sum = 0
            for i = 1, 10 do
                sum = sum + i
            end
            return sum
        ")?;
        assert_eq!(result.as_i64(), Some(55)); // Result should be the same

        Ok(())
    }
    #[tokio::test]
    async fn test_busysleep_time() -> Result<()> {
        let mut runtime = new_runtime()?;
        runtime.enable_timer_injection(true);
        let _lua = runtime.lua();
        let start = std::time::Instant::now();
        let _result = runtime.execute("
        local start_time = os.clock()
        local current_time = start_time
        while current_time - start_time < 0.1 do
            current_time = os.clock()
        end
        ");
        // check if the thing slept for more than 0.11 seconds
        let elapsed = start.elapsed().as_secs_f64();
        println!("Elapsed time: {}", elapsed);
        assert!(elapsed > 0.11);
        Ok(())
    }
}
