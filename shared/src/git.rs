#[allow(dead_code)]
pub fn git_commit_hash() -> &'static str {
    &env!("GIT_COMMIT_HASH")[..8]
}

#[allow(dead_code)]
pub fn git_user_name() -> &'static str {
    env!("GIT_USER_NAME")
}

#[allow(dead_code)]
pub fn git_tainted() -> bool {
    env!("GIT_TAINTED") == "true"
}