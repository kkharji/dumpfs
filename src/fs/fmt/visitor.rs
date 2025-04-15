use std::fmt::Write;

use super::{error::FsFmtResult, opts};
use crate::fs::nodes;

/// Trait for visiting nodes in the filesystem tree.
/// Implementors define how each node type is formatted.
pub trait FsNodeVisitor {
    /// Provides access to the formatting options.
    /// This fulfills the design goal of the visitor needing configuration access.
    fn opts(&self) -> &opts::FsFmtOpts;

    /// Called before visiting the contents of a directory.
    /// `writer`: The output stream.
    /// `node`: The directory node being visited.
    /// `depth`: The current depth in the tree (0 for root).
    fn visit_directory_pre<W: Write>(
        &mut self,
        writer: &mut W,
        node: &nodes::FsDirectoryNode,
        depth: usize,
    ) -> FsFmtResult;

    /// Called after visiting the contents of a directory.
    fn visit_directory_post<W: Write>(
        &mut self,
        writer: &mut W,
        node: &nodes::FsDirectoryNode,
        depth: usize,
    ) -> FsFmtResult;

    /// Called when visiting a text file node.
    fn visit_file<W: Write>(
        &mut self,
        writer: &mut W,
        node: &nodes::FsFileNode,
        depth: usize,
    ) -> FsFmtResult;

    /// Called when visiting a binary file node.
    fn visit_binary<W: Write>(
        &mut self,
        writer: &mut W,
        node: &nodes::FsBinaryNode,
        depth: usize,
    ) -> FsFmtResult;

    /// Called when visiting a symlink node.
    fn visit_symlink<W: Write>(
        &mut self,
        writer: &mut W,
        node: &nodes::FsSymlinkNode,
        depth: usize,
    ) -> FsFmtResult;
}
