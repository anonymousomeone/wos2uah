use mlua::Lua;
use mlua::Result as LuaResult;
use std::time::Duration;
use tokio::time::sleep;
/// Creates a lua function to sleep for `duration_secs` seconds
pub fn create_async_sleep_fn(lua: &Lua) -> LuaResult<mlua::Function> {
    lua.create_async_function(move |_lua: Lua, duration_secs: f64| async move {
        let duration = Duration::from_secs_f64(duration_secs);
        sleep(duration).await;
        Ok(())
    })
}
/// Creates a lua function to sleep for `duration_nanos` nanoseconds
pub fn create_async_sleepnano_fn(lua: &Lua) -> LuaResult<mlua::Function> {
    lua.create_async_function(move |_lua: Lua, duration_nanos: u64| async move {
        let duration = Duration::from_nanos(duration_nanos);
        sleep(duration).await;
        Ok(())
    })
}