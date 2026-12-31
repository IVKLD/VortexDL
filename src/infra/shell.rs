/// Quotes a value for safe use as a single POSIX shell argument.
pub fn shell_quote(value: &str) -> String {
    format!("'{}'", value.replace('\'', "'\\''"))
}
