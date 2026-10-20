/// Removes the lines that are comments. Comments after a value are not supported,
/// which keeps this from having to understand JSON strings.
pub fn strip_comments(source: &str) -> String {
    source
        .lines()
        .filter(|line| !line.trim_start().starts_with("//"))
        .collect::<Vec<_>>()
        .join("\n")
}
