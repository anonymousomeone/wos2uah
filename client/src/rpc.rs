use std::sync::Mutex;
use once_cell::sync::Lazy;
use shared::{git::git_commit_hash, git::git_tainted, git::git_user_name};
use discord_rich_presence::{activity, DiscordIpc, DiscordIpcClient};
use tracing::info;

pub static DISCORD_CLIENT: Lazy<Mutex<Option<DiscordIpcClient>>> = Lazy::new(|| Mutex::new(None));
pub fn rich_presence_asset_for_user(user: &str) -> &str {
    match user {
        "Gabriella Casap" => "gabriella",
        "anonymousomeone" => "zal",
        "thecreare" => "creare",
        _ => "ruper",
    }
}

pub fn init_rpc() {
    let discord_start_timestamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs() as i64;

    let discord_result = DiscordIpcClient::new("1359999897759125545")
        .map_err(|e| e.to_string())
        .and_then(|mut client| client.connect().map(|_| client).map_err(|e| e.to_string()));

    match discord_result {
        Ok(mut client) => {
            let _ = client.set_activity(
                activity::Activity::new()
                    .state(&format!(
                        "wos 2 game engin {}",
                        if git_tainted() { " (tainted)" } else { "" }
                    ))
                    .details(&format!(
                        "built by {}, hash {}",
                        git_user_name(),
                        git_commit_hash()
                    ))
                    .assets(
                        activity::Assets::new()
                            .small_image(rich_presence_asset_for_user(git_user_name())),
                    )
                    .timestamps(activity::Timestamps::new().start(discord_start_timestamp)),
            );
            *DISCORD_CLIENT.lock().unwrap() = Some(client);
        }
        Err(e) => {
            info!("Discord RPC connection failed: {}. ", e);
        }
    }

    let orig_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |panic_info| {
        orig_hook(panic_info);
        if std::thread::current().name() == Some("main") {
            if let Some(mut client) = DISCORD_CLIENT.lock().unwrap().take() {
                let _ = client.close();
            }
        }
    }));
}
