use crate::fs::nodes::FileDetail;
use dashmap::DashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};

/// Holds statistics collected during the scan, using atomics for thread safety.
#[derive(Debug, Default)]
pub struct FsScanStats {
    // Processed counts
    pub(super) text_files_processed: AtomicUsize,
    pub(super) binary_files_processed: AtomicUsize,
    pub(super) symlinks_processed: AtomicUsize,
    pub(super) directories_processed: AtomicUsize,
    // Content stats
    pub(super) total_lines: AtomicUsize, // From text files where content was read
    pub(super) total_chars: AtomicUsize, // From text files where content was read
    pub(super) total_bytes: AtomicU64,   // Sum of metadata sizes of processed entries
    // Skipped/Error counts
    pub(super) files_skipped_large_content: AtomicUsize, // Exceeded max_file_size_for_content
    pub(super) files_skipped_read_error: AtomicUsize,    // IO error during content read attempt
    pub(super) entries_skipped_date: AtomicUsize,        // Filtered by modification time
    pub(super) entries_skipped_permission: AtomicUsize,  // Filtered by permissions
    pub(super) entries_skipped_error: AtomicUsize, // Generic errors (walker, metadata, symlink read, processing)
    // Internal counts
    pub(super) walker_paths_sent: AtomicUsize, // Paths successfully sent by walker to channel
    // Detailed info (if needed later)
    pub(super) file_details: DashMap<PathBuf, FileDetail>, // Stores lines/chars per file if read
    // Token count (if calculated)
    pub(super) total_tokens: AtomicUsize,
}

impl FsScanStats {
    /// Creates a new, empty `ScanStats` instance.
    pub(crate) fn new() -> Self {
        Self::default()
    }

    // --- Public Accessors ---

    pub fn text_files_processed(&self) -> usize {
        self.text_files_processed.load(Ordering::Relaxed)
    }
    pub fn binary_files_processed(&self) -> usize {
        self.binary_files_processed.load(Ordering::Relaxed)
    }
    pub fn symlinks_processed(&self) -> usize {
        self.symlinks_processed.load(Ordering::Relaxed)
    }
    pub fn directories_processed(&self) -> usize {
        self.directories_processed.load(Ordering::Relaxed)
    }
    pub fn total_lines(&self) -> usize {
        self.total_lines.load(Ordering::Relaxed)
    }
    pub fn total_chars(&self) -> usize {
        self.total_chars.load(Ordering::Relaxed)
    }
    /// Total size in bytes based on metadata of processed entries.
    pub fn total_bytes(&self) -> u64 {
        self.total_bytes.load(Ordering::Relaxed)
    }
    pub fn files_skipped_large_content(&self) -> usize {
        self.files_skipped_large_content.load(Ordering::Relaxed)
    }
    pub fn files_skipped_read_error(&self) -> usize {
        self.files_skipped_read_error.load(Ordering::Relaxed)
    }
    pub fn entries_skipped_date(&self) -> usize {
        self.entries_skipped_date.load(Ordering::Relaxed)
    }
    pub fn entries_skipped_permission(&self) -> usize {
        self.entries_skipped_permission.load(Ordering::Relaxed)
    }
    /// Count of entries skipped due to various errors (walker, metadata, etc.).
    pub fn entries_skipped_error(&self) -> usize {
        self.entries_skipped_error.load(Ordering::Relaxed)
    }
    /// Number of paths sent by the walker (before processing filters).
    pub fn walker_paths_sent(&self) -> usize {
        self.walker_paths_sent.load(Ordering::Relaxed)
    }
    /// Provides access to the map containing line/char details for processed text files.
    pub fn file_details(&self) -> &DashMap<PathBuf, FileDetail> {
        &self.file_details
    }
    /// Total number of entries successfully processed and included in the final tree structure.
    pub fn total_entries_processed(&self) -> usize {
        self.text_files_processed()
            + self.binary_files_processed()
            + self.symlinks_processed()
            + self.directories_processed()
    }
    /// Total number of entries skipped due to filtering or errors during processing.
    pub fn total_entries_skipped(&self) -> usize {
        self.entries_skipped_date()
            + self.entries_skipped_permission()
            + self.entries_skipped_error()
            + self.files_skipped_large_content() // Content size is a filter
            + self.files_skipped_read_error() // Treat read error as a skip reason
    }
    /// Total number of tokens counted (if requested).
    pub fn total_tokens(&self) -> usize {
        self.total_tokens.load(Ordering::Relaxed)
    }
}
