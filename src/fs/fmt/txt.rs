use super::{error::FsFmtResult, opts, visitor};
use crate::fs::nodes;
use chrono::{DateTime, Local};
use std::{fmt::Write, path::Path};

/// Formats the filesystem tree as Markdown.
pub struct TxtFmt<'a> {
    opts: &'a opts::FsFmtOpts,
}

pub fn create(opts: &opts::FsFmtOpts) -> TxtFmt<'_> {
    TxtFmt { opts }
}

impl visitor::FsNodeVisitor for TxtFmt<'_> {
    fn opts(&self) -> &opts::FsFmtOpts {
        self.opts
    }

    fn visit_directory_pre<W: Write>(
        &mut self,
        writer: &mut W,
        node: &nodes::FsDirectoryNode,
        depth: usize,
    ) -> FsFmtResult {
        if self.opts.include_dir_sections && depth > 0 {
            // Use heading level based on depth, starting from H2 (H1 is for root title)
            let header_level = "#".repeat(std::cmp::max(2, depth + 1));
            writeln!(
                writer,
                "{} **{}/** {}",
                header_level,
                node.path.display(),
                self.format_metadata(&node.metadata)
            )?;
            writeln!(writer)?;
        }
        if depth == 0 {
            writeln!(writer, "<codebase name=\"{}\">\n", node.name)?;
            let name = node.path.file_name().unwrap_or_default().to_string_lossy();
            writeln!(writer, "# {}\n", node.name)?;
            if self.opts.include_source_details {
                writeln!(
                    writer,
                    "<!-- {name} DIRECTORY PATH: `{}` -->\n",
                    node.path.display()
                )?;
            }
            if !self.opts.omit_summary {
                writeln!(writer, "## Purpose

This file contains a packed representation of the entire codebase. It is designed to be easily consumable for analysis, code review, or other automated processes.

## Usage Guidelines
- This picked version is as read-only. Any changes should be made to the
  original source files, not this packed version.
- When processing this file, use the file path to distinguish
  between different files in the repository.
- Be aware that this file may contain sensitive information. Handle it with
  the same level of security as you would the original repository.

## Notes
- Some files may have been excluded based on .gitignore rules.
")?;
            }
            if self.opts.include_tree_outline {
                // Create level 1 heading for the root directory
                writeln!(writer, "## Outline")?;
                writeln!(writer)?;
                self.write_tree_outline(writer, node, 0)?;
                writeln!(writer)?;
                writeln!(writer)?;
            }
        }
        Ok(())
    }

    fn visit_directory_post<W: Write>(
        &mut self,
        writer: &mut W,
        node: &nodes::FsDirectoryNode,
        depth: usize,
    ) -> FsFmtResult {
        if depth == 0 {
            writeln!(writer, "</codebase> <!-- end {}", node.name)?;
        }
        // Markdown doesn't need explicit closing tags for directories/sections
        Ok(())
    }

    fn visit_file<W: Write>(
        &mut self,
        writer: &mut W,
        node: &nodes::FsFileNode,
        depth: usize,
    ) -> FsFmtResult {
        let header_level = if self.opts.include_dir_sections {
            "#".repeat(std::cmp::max(1, depth + 2))
        } else {
            "###".to_string()
        };

        writeln!(
            writer,
            "{header_level} FILE: **{}**{}\n",
            node.path.display(),
            self.format_metadata(&node.metadata)
        )?;
        if !self.opts.omit_file_contents {
            if let Some(content) = &node.content {
                let lang = self.get_code_fence_lang(&node.path);
                writeln!(writer, "```{}", lang)?;
                // Write content line by line with indentation
                for line in content.lines() {
                    self.write_indent(writer, depth + 1)?;
                    writeln!(writer, "{}", line)?;
                }
                writeln!(writer, "```")?;
            } else {
                writeln!(writer, "*Content not available or read*")?;
            }
        }
        writeln!(writer).map_err(Into::into)
    }

    fn visit_binary<W: Write>(
        &mut self,
        writer: &mut W,
        node: &nodes::FsBinaryNode,
        depth: usize,
    ) -> FsFmtResult {
        self.write_indent(writer, depth)?;
        writeln!(
            writer,
            "- **`{}`** [Binary] {}",
            node.path.display(),
            self.format_metadata(&node.metadata)
        )?;
        writeln!(writer).map_err(Into::into)
    }

    fn visit_symlink<W: Write>(
        &mut self,
        writer: &mut W,
        node: &nodes::FsSymlinkNode,
        depth: usize,
    ) -> FsFmtResult {
        self.write_indent(writer, depth)?;
        let target_info = if self.opts.show_symlink_targets {
            format!(" -> {}", node.target)
        } else {
            String::new()
        };
        writeln!(
            writer,
            "- **`{}`** [Symlink]{} {}",
            node.path.display(),
            target_info,
            self.format_metadata(&node.metadata)
        )?;
        writeln!(writer).map_err(Into::into)
    }
}

impl TxtFmt<'_> {
    fn write_indent<W: Write>(&self, writer: &mut W, depth: usize) -> FsFmtResult {
        write!(writer, "{}", "  ".repeat(depth)).map_err(Into::into)
    }

    fn format_metadata(&self, meta: &nodes::FsMetadata) -> String {
        if !self.opts.show_metadata {
            return String::new();
        }
        let mut parts = Vec::new();
        if self.opts.show_permissions {
            // Simple octal representation
            parts.push(format!("perms={:04o}", meta.permissions & 0o7777));
        }
        if self.opts.show_size && meta.file_type != nodes::FsFileType::Directory {
            parts.push(format!("size={}", meta.size));
        }
        if self.opts.show_modified {
            let datetime: DateTime<Local> = meta.modified.into();
            parts.push(format!("modified={}", datetime.format("%Y-%m-%d %H:%M:%S")));
        }
        if !parts.is_empty() {
            format!(" `({})`", parts.join(", "))
        } else {
            String::new()
        }
    }

    fn get_code_fence_lang(&self, path: &Path) -> String {
        path.extension()
            .and_then(|ext| ext.to_str())
            .unwrap_or("")
            .to_lowercase()
    }

    /// Creates a tree outline of the directory structure
    fn write_tree_outline<W: Write>(
        &self,
        writer: &mut W,
        node: &nodes::FsDirectoryNode,
        depth: usize,
    ) -> FsFmtResult {
        if depth > 0 {
            self.write_indent(writer, depth - 1)?;
            writeln!(writer, "- **{}/**", node.name)?;
        }

        // Sort contents: directories first, then files, all alphabetically
        let mut dirs = Vec::new();
        let mut files = Vec::new();

        for child in &node.contents {
            match child {
                nodes::FsNode::Directory(dir) => dirs.push(dir),
                _ => files.push(child),
            }
        }

        // Sort directories and files by name
        dirs.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
        files.sort_by_key(|a| a.name().to_lowercase());

        // Process directories recursively
        for dir in dirs {
            self.write_tree_outline(writer, dir, depth + 1)?;
        }

        // List files (without recursion)
        for file in files {
            self.write_indent(writer, depth)?;
            match file {
                nodes::FsNode::File(f) => writeln!(writer, "- {}", f.name)?,
                nodes::FsNode::Binary(b) => writeln!(writer, "- {} [Binary]", b.name)?,
                nodes::FsNode::Symlink(s) => {
                    let target_info = if self.opts.show_symlink_targets {
                        format!(" -> {}", s.target)
                    } else {
                        String::new()
                    };
                    writeln!(writer, "- {} [Symlink]{}", s.name, target_info)?;
                }
                _ => {} // Should not happen since we filtered out directories
            }
        }

        Ok(())
    }
}
