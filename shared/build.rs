use std::process::Command;
use std::str;

fn main() {
    // Get commit hash
    let commit_output = Command::new("git")
        .args(&["rev-parse", "HEAD"])
        .output()
        .expect("Failed to execute git rev-parse");

    let git_hash = str::from_utf8(&commit_output.stdout)
        .expect("Git output not valid UTF-8")
        .trim();

    println!("cargo:rustc-env=GIT_COMMIT_HASH={}", git_hash);

    // Get Git username
    let name_output = Command::new("git")
        .args(&["config", "user.name"])
        .output()
        .expect("Failed to execute git config user.name");

    let git_user = str::from_utf8(&name_output.stdout)
        .unwrap_or("unknown")
        .trim();

    println!("cargo:rustc-env=GIT_USER_NAME={}", git_user);
    
    let status_output = Command::new("git")
        .args(&["status", "--porcelain"])
        .output()
        .expect("Failed to execute git status");
    
    let has_uncommitted = !status_output.stdout.is_empty();
    
    let unpushed_output = Command::new("git")
        .args(&["log", "@{u}..", "--oneline"])
        .output();
        
    let has_unpushed = match unpushed_output {
        Ok(output) => !output.stdout.is_empty(),
        Err(_) => false,
    };
    
    let is_tainted = has_uncommitted || has_unpushed;
    
    println!("cargo:rustc-env=GIT_TAINTED={}", is_tainted);
}
