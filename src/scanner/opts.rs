// ============================================================================
// --- File: src/opts.rs ---
// Purpose: Defines the configuration options for the scanner.
// ============================================================================

use std::{path::PathBuf, time::SystemTime};

/// Configuration options for the filesystem scanner.
#[derive(Debug, Clone)]
pub struct ScannerOpts {
    // --- Filtering & Traversal ---
    pub respect_gitignore: bool,
    pub respect_git_global: bool,
    pub respect_git_exclude: bool,
    pub custom_ignore_path: Option<PathBuf>,
    pub ignore_patterns: Vec<String>,
    pub include_patterns: Vec<String>,
    pub follow_symlinks: bool,
    pub hidden: bool,                    // Whether to skip hidden files/dirs
    pub max_depth: Option<usize>,
    pub modified_after: Option<SystemTime>,
    pub modified_before: Option<SystemTime>,
    pub permissions_filter: Option<u32>, // Filter by Unix permissions (masked)

    // --- Content & Heuristics ---
    /// Maximum file size in bytes to attempt reading content. `None` means no limit.
    pub max_file_size_for_content: Option<u64>,
    /// Whether to attempt reading text file content.
    pub read_content: bool,
    /// Ratio of non-control characters required to classify a file as text.
    pub text_detection_ratio: f32,
    /// Number of bytes to read from the start of a file for text detection heuristic.
    pub text_detection_buffer_size: usize,

    // --- Performance & Concurrency ---
    /// Number of threads for the `ignore` crate's parallel walker. `None` uses `num_cpus`.
    pub num_walker_threads: Option<usize>,
    /// Number of threads for the processing pool (metadata, content). `None` uses Rayon's default (usually `num_cpus`).
    pub num_processor_threads: Option<usize>,
    /// Capacity of the channel between walker and processors.
    pub channel_capacity: usize,
}

impl Default for ScannerOpts {
    /// Provides sensible default values for scanner options.
    fn default() -> Self {
        Self {
            // Filtering & Traversal Defaults
            respect_gitignore: true,
            respect_git_global: true,
            respect_git_exclude: true,
            custom_ignore_path: None,
            ignore_patterns: Vec::new(),
            include_patterns: Vec::new(),
            follow_symlinks: false,
            hidden: false,                // By default, include hidden files/dirs
            max_depth: None,
            modified_after: None,
            modified_before: None,
            permissions_filter: None,
            // Content & Heuristics Defaults
            max_file_size_for_content: Some(2 * 1024 * 1024), // 2 MiB limit for content
            read_content: true,
            text_detection_ratio: 0.9, // Require 90% printable chars for text
            text_detection_buffer_size: 8192, // Read 8KiB for heuristic
            // Performance & Concurrency Defaults
            num_walker_threads: None,    // Use default (num_cpus)
            num_processor_threads: None, // Use default (num_cpus)
            channel_capacity: 1000,      // Default channel buffer size
        }
    }
}
