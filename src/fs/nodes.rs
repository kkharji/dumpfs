use std::{path::PathBuf, time::SystemTime};

/// Classifies the general type of a filesystem entry, potentially using heuristics.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum FileType {
    TextFile,
    BinaryFile,
    Symlink,
    Directory,
    Other,
}

/// Common metadata associated with a filesystem entry.
#[derive(Debug, Clone)]
pub struct Metadata {
    pub size: u64,
    pub modified: SystemTime,
    pub permissions: u32,
    pub file_type: FileType,
}

/// Represents a directory in the scanned tree.
#[derive(Debug, Clone)]
pub struct DirectoryNode {
    pub name: String,
    pub path: PathBuf,
    pub metadata: Metadata,
    pub contents: Vec<FsNode>,
}

/// Represents a regular file identified as likely text-based.
#[derive(Debug, Clone)]
pub struct FileNode {
    pub name: String,
    pub path: PathBuf,
    pub metadata: Metadata,
    pub content: Option<String>,
    pub lines: Option<usize>,
    pub chars: Option<usize>,
}

/// Represents a regular file identified as likely binary.
#[derive(Debug, Clone)]
pub struct BinaryNode {
    pub name: String,
    pub path: PathBuf,
    pub metadata: Metadata,
}

/// Represents a symbolic link.
#[derive(Debug, Clone)]
pub struct SymlinkNode {
    pub name: String,
    pub path: PathBuf,
    pub metadata: Metadata,
    pub target: String,
    pub target_is_dir: Option<bool>,
    pub target_exists: Option<bool>,
}

/// Enum representing any type of node in the scanned filesystem tree.
#[derive(Debug, Clone)]
pub enum FsNode {
    Directory(DirectoryNode),
    File(FileNode),
    Binary(BinaryNode),
    Symlink(SymlinkNode),
}

impl FsNode {
    /// Returns the relative path of the node.
    pub fn path(&self) -> &PathBuf {
        match self {
            FsNode::Directory(d) => &d.path,
            FsNode::File(f) => &f.path,
            FsNode::Binary(b) => &b.path,
            FsNode::Symlink(s) => &s.path,
        }
    }

    /// Returns the name (filename or directory name) of the node.
    pub fn name(&self) -> &str {
        match self {
            FsNode::Directory(d) => &d.name,
            FsNode::File(f) => &f.name,
            FsNode::Binary(b) => &b.name,
            FsNode::Symlink(s) => &s.name,
        }
    }

    /// Returns the metadata associated with the node.
    pub fn metadata(&self) -> &Metadata {
        match self {
            FsNode::Directory(d) => &d.metadata,
            FsNode::File(f) => &f.metadata,
            FsNode::Binary(b) => &b.metadata,
            FsNode::Symlink(s) => &s.metadata,
        }
    }
}

/// Contains details extracted from text files (line/char counts).
#[derive(Debug, Clone, Default)]
pub struct FileDetail {
    pub lines: usize,
    pub chars: usize,
}
