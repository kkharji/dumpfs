use std::{path::Path, sync::Mutex};

use dashmap::DashMap;

use crate::remote::RemoteInfo;

pub struct Scanner<'a> {
    pub root: &'a Path,
    pub progress: Option<()>,
    pub remote: Option<&'a RemoteInfo>,
    pub stats: Mutex<ScanStats>,
}

/// Scanner statistics
#[derive(Debug, Clone, Default)]
pub struct ScanStats {
    /// Number of files processed
    pub files_processed: usize,
    /// Total number of lines
    pub total_lines: usize,
    /// Total number of characters
    pub total_chars: usize,
    /// Total number of tokens (if tokenizer is enabled)
    pub total_tokens: Option<usize>,
    /// Details for each file
    pub file_details: DashMap<String, ()>,
    /// Token cache hits (if tokenizer caching is enabled)
    pub token_cache_hits: Option<usize>,
    /// Token cache misses (if tokenizer caching is enabled)
    pub token_cache_misses: Option<usize>,
}

/// Represents a directory in the file system
#[derive(Debug, Clone)]
pub struct ScanData {}
