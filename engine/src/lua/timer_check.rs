use std::time::Instant;
use std::time::Duration as StdDuration;
use mlua::Function;
use crate::lua::runtime::{SANDBOX_DATA, SandboxData};
use crate::data::{MAX_TIME, TICK_DURATION};
/// Restricts CPU usage in lua sandboxes
pub fn create_timer_function(lua: &mlua::Lua) -> mlua::Result<Function> {
    // Although this is still an async function, we now perform a busy-wait
    // so that CPU time is actually consumed.
    lua.create_async_function(move |lua, ()| async move {
        // Retrieve the sandbox identifier from Lua globals.
        let sandbox_id: String = lua.globals().get("__SANDBOX_ID")?;
        let now = Instant::now();

        // Update sandbox data: record elapsed time and accumulate CPU usage.
        // total_execution_time now represents the total busy time of the thread since start.
        // We compute the current tick's CPU time as the remainder modulo TICK_DURATION.
        let (_elapsed, _total_time, tick_cpu_time, should_sleep) = {
            let mut data = SANDBOX_DATA.lock().unwrap();
            let sandbox_data = data.entry(sandbox_id.clone()).or_insert_with(|| {
                SandboxData {
                    last_check_time: now,
                    total_execution_time: 0.0,
                }
            });
            let elapsed = now.duration_since(sandbox_data.last_check_time).as_secs_f64();
            sandbox_data.total_execution_time += elapsed;
            let total_time = sandbox_data.total_execution_time;
            let tick_cpu_time = total_time % TICK_DURATION;
            let should_sleep = tick_cpu_time > MAX_TIME;
            if should_sleep {
            }
            (elapsed, total_time, tick_cpu_time, should_sleep)
        };

        // If the CPU time used within the current tick exceeds MAX_TIME, busy-wait.
        if should_sleep {
            let busy_wait_duration = (TICK_DURATION - tick_cpu_time).max(0.0);
            if busy_wait_duration > 0.0 {
                let target = Instant::now() + StdDuration::from_secs_f64(busy_wait_duration);
                while Instant::now() < target {
                    std::hint::spin_loop();
                }
            } else {
            }
            // Update last_check_time so that elapsed will be measured from now on.
            let mut data = SANDBOX_DATA.lock().unwrap();
            if let Some(sandbox_data) = data.get_mut(&sandbox_id) {
                sandbox_data.last_check_time = Instant::now();
            }
        }
        Ok(())
    })
}
