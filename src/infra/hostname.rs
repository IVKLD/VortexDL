/// Returns the machine hostname from the environment or the given fallback.
pub fn hostname_or(default: &str) -> String {
    std::env::var("HOSTNAME")
        .or_else(|_| std::env::var("COMPUTERNAME"))
        .unwrap_or_else(|_| default.to_string())
}
