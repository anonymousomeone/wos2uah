pub mod runtime;
pub mod env;
pub mod util;
pub mod async_util;
pub mod full_moon_utils;
#[cfg(test)]
mod tests;

pub mod timer_check;
pub use runtime::{LuaRuntime, ExecutionResult};
pub use env::{LuaEnv, register_env_lib, remove_env_lib, get_registered_libs};

pub type Result<T> = std::result::Result<T, mlua::Error>;

// Define all standard libraries
const STANDARD_LIBS: &[&str] = &["math", "table", "string", "coroutine", "utf8", "debug", "os", "task"];
/// Creates a new lua runtime
pub fn new_runtime() -> Result<LuaRuntime> {
    if tokio::runtime::Handle::try_current().is_ok() {
        std::thread::spawn(|| {
            let rt = tokio::runtime::Builder::new_multi_thread()
                .enable_all()
                .build()
                .unwrap();
            rt.block_on(async {
                LuaRuntime::new_with_libs(STANDARD_LIBS).await
            })
        })
        .join()
        .unwrap()
    } else {
        let rt = tokio::runtime::Runtime::new().unwrap();
        rt.block_on(async {
            LuaRuntime::new_with_libs(STANDARD_LIBS).await
        })
    }
}


pub async fn new_runtime_async() -> Result<LuaRuntime> {
    LuaRuntime::new_with_libs(STANDARD_LIBS).await
}
