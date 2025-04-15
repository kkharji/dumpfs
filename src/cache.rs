use std::path::PathBuf;

static PREFIX: &str = "dumpml";

#[inline]
pub const fn prefix() -> &'static str {
    PREFIX
}

pub fn dir() -> PathBuf {
    std::env::var_os("XDG_CACHE_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("~/.cache"))
        .join(prefix())
}
