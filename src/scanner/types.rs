// ============================================================================
// --- File: src/types.rs ---
// Purpose: Defines the core data structures representing filesystem entities.
// ============================================================================

use std::{path::PathBuf, time::SystemTime};

/// Classifies the general type of a filesystem entry, potentially using heuristics.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum FileType {
    TextFile,
    BinaryFile,
    Symlink,
    Directory,
    Other, // Represents pipes, sockets, char/block devices etc.
}

/// Common metadata associated with a filesystem entry.
#[derive(Debug, Clone)]
pub struct Metadata {
    pub size: u64,
    pub modified: SystemTime,
    /// File permissions (Unix mode, masked). 0 on non-Unix or if retrieval fails.
    pub permissions: u32,
    /// The determined type of the file.
    pub file_type: FileType,
}

/// Represents a directory in the scanned tree.
#[derive(Debug, Clone)]
pub struct DirectoryNode {
    pub name: String,
    /// Path relative to the scan root.
    pub path: PathBuf,
    pub metadata: Metadata,
    /// Child nodes (files, subdirectories, symlinks) contained within this directory.
    pub contents: Vec<Node>,
}

/// Represents a regular file identified as likely text-based.
#[derive(Debug, Clone)]
pub struct FileNode {
    pub name: String,
    /// Path relative to the scan root.
    pub path: PathBuf,
    pub metadata: Metadata,
    /// File content, if read successfully and within size limits.
    pub content: Option<String>,
    /// Number of lines, if content was read/analyzed.
    pub lines: Option<usize>,
    /// Number of characters, if content was read/analyzed.
    pub chars: Option<usize>,
}

/// Represents a regular file identified as likely binary.
#[derive(Debug, Clone)]
pub struct BinaryNode {
    pub name: String,
    /// Path relative to the scan root.
    pub path: PathBuf,
    pub metadata: Metadata,
}

/// Represents a symbolic link.
#[derive(Debug, Clone)]
pub struct SymlinkNode {
    pub name: String,
    /// Path relative to the scan root.
    pub path: PathBuf,
    pub metadata: Metadata, // Metadata of the link itself
    /// The target path the symlink points to (as a string).
    pub target: String,
    /// Whether the target path exists and is a directory (requires resolving the link).
    pub target_is_dir: Option<bool>,
    /// Whether the target path exists (requires resolving the link).
    pub target_exists: Option<bool>,
}

/// Enum representing any type of node in the scanned filesystem tree.
#[derive(Debug, Clone)]
pub enum Node {
    Directory(DirectoryNode),
    File(FileNode),
    Binary(BinaryNode),
    Symlink(SymlinkNode),
}

impl Node {
    /// Returns the relative path of the node.
    pub fn path(&self) -> &PathBuf {
        match self {
            Node::Directory(d) => &d.path,
            Node::File(f) => &f.path,
            Node::Binary(b) => &b.path,
            Node::Symlink(s) => &s.path,
        }
    }

    /// Returns the name (filename or directory name) of the node.
    pub fn name(&self) -> &str {
        match self {
            Node::Directory(d) => &d.name,
            Node::File(f) => &f.name,
            Node::Binary(b) => &b.name,
            Node::Symlink(s) => &s.name,
        }
    }

    /// Returns the metadata associated with the node.
    pub fn metadata(&self) -> &Metadata {
        match self {
            Node::Directory(d) => &d.metadata,
            Node::File(f) => &f.metadata,
            Node::Binary(b) => &b.metadata,
            Node::Symlink(s) => &s.metadata,
        }
    }
}

/// Contains details extracted from text files (line/char counts).
#[derive(Debug, Clone, Default)]
pub struct FileDetail {
    pub lines: usize,
    pub chars: usize,
}
