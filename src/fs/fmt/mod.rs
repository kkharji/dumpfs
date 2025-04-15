#![allow(dead_code)]
//! Filesystem Formatter Module
//!
//! Provides flexible formatting of filesystem nodes (crate::types::Node) into various output formats.
//!
//! # Architecture
//!
//! The formatters use a Visitor pattern to traverse the filesystem tree and generate formatted output.
//! Each concrete formatter implements the FsNodeVisitor trait to define format-specific behavior.
//!
//! ## Available Formats
//!
//! - XML: Wraps files in semantic XML tags with language-specific code blocks
//! - Markdown: Creates a hierarchical document with section separators
//! - JSON: Serializes the tree structure using serde
//!
//! ## Key Types
//!
//! - `FsWriteFormat`: Enum of supported output formats
//! - `FsFmtOpts`: Configuration options controlling formatting behavior
//! - `FsFormatter`: Factory that creates concrete formatters based on options
//! - `FsNodeVisitor`: Trait defining the visitor interface for tree traversal

mod error;
mod opts;
mod txt;
mod visitor;
use std::{fmt::Write, io::BufWriter, path::Path};

use super::{FsDirectoryNode, nodes::FsNode};
use error::FsFmtResult;

pub use error::FsFmtError;
pub use opts::*;
use visitor::FsNodeVisitor;

/// Factory and orchestrator for formatting FsNode trees.
pub struct FsFormatter<'a> {
    opts: FsFmtOpts,
    root_node: &'a FsDirectoryNode,
}

impl<'a> FsFormatter<'a> {
    /// Creates a new formatter for the given options and root node.
    pub fn new(opts: FsFmtOpts, root_node: &'a FsDirectoryNode) -> Self {
        FsFormatter { opts, root_node }
    }

    /// Writes the formatted output to any `io::Write` implementation.
    pub fn write<W: Write>(&self, w: &mut W) -> FsFmtResult {
        let depth = 0;

        match self.opts.format {
            FsWriteFormat::Md => {
                let mut formatter = txt::create(&self.opts);
                formatter.visit_directory_pre(w, self.root_node, depth)?;
                self.root_node
                    .contents
                    .iter()
                    .try_for_each(|c| traverse(w, &mut formatter, c, depth + 1))?;
                formatter.visit_directory_post(w, self.root_node, depth)
            }
            FsWriteFormat::Xml => {
                todo!()
                //let mut xml_formatter = XmlFormatter::new(&self.opts);
                //// Typically wrap the entire output in a root element
                //writeln!(writer, "<filesystem_dump>")?; // Root element
                //self.traverse(writer, &mut xml_formatter, self.root_node, 1)?; // Start depth at 1 due to root
                //writeln!(writer, "</filesystem_dump>")
            }
            FsWriteFormat::Json => {
                todo!()
            }
        }
    }

    /// Helper method to save the formatted output directly to a file.
    pub fn save<P: AsRef<Path>>(&self, file_path: P) -> FsFmtResult {
        let f = std::fs::File::create(file_path)?;
        let mut w = BufWriter::new(f);
        let mut b = String::new();
        self.write(&mut b)?;
        std::io::Write::write_all(&mut w, b.as_bytes())?;
        Ok(())
    }
}

fn traverse<W: Write, V: visitor::FsNodeVisitor>(
    w: &mut W,
    v: &mut V,
    n: &FsNode,
    d: usize,
) -> FsFmtResult {
    match n {
        FsNode::Directory(dir) => {
            v.visit_directory_pre(w, dir, d)?;
            dir.contents
                .iter()
                .try_for_each(|c| traverse(w, v, c, d + 1))?;
            v.visit_directory_post(w, dir, d)
        }
        FsNode::File(file) => v.visit_file(w, file, d),
        FsNode::Binary(bin) => v.visit_binary(w, bin, d),
        FsNode::Symlink(sym) => v.visit_symlink(w, sym, d),
    }
}

pub fn save<P: AsRef<Path>>(
    opts: FsFmtOpts,
    root_node: &FsDirectoryNode,
    file_path: P,
) -> FsFmtResult {
    let formatter = FsFormatter { opts, root_node };
    formatter.save(file_path)
}

pub fn write_to<W: Write>(opts: FsFmtOpts, root_node: &FsDirectoryNode, w: &mut W) -> FsFmtResult {
    let formatter = FsFormatter { opts, root_node };
    formatter.write(w)
}
