/// Specifies the desired output format for the filesystem tree.
#[derive(Clone, Default, Debug)]
pub enum FsWriteFormat {
    /// Markdown format (`.md`)
    #[default]
    Md,
    /// XML format (`.xml`)
    Xml,
    /// JSON format (`.json`)
    Json,
}

impl FsWriteFormat {
    /// Returns the file extension for this format (without the dot).
    pub fn extension(&self) -> &'static str {
        match self {
            FsWriteFormat::Md => "md",
            FsWriteFormat::Xml => "xml",
            FsWriteFormat::Json => "json",
        }
    }
}

/// Configuration options controlling formatter behavior.
#[derive(Clone, Debug)]
pub struct FsFmtOpts {
    /// Output format to generate.
    pub format: FsWriteFormat,
    /// Maximum line width for formatted output (guideline, not strictly enforced everywhere).
    pub max_width: usize,
    /// Whether to include file/directory metadata comments or attributes.
    pub show_metadata: bool,
    /// Whether to show Unix permission bits (within metadata).
    pub show_permissions: bool,
    /// Whether to show file sizes (within metadata).
    pub show_size: bool,
    /// Whether to show modification times (within metadata).
    pub show_modified: bool,
    /// Whether to show symlink target paths clearly.
    pub show_symlink_targets: bool,
    /// Whether to exclude file contents from output (e.g., for structure-only views).
    pub omit_file_contents: bool,
    /// Whether to exclude file contents from output (e.g., for structure-only views).
    pub include_dir_sections: bool,
    /// Whether to include a tree outline of directory structure at the beginning
    pub include_tree_outline: bool,
    /// Whether to ensure that output format is parsable for given schema
    pub parsable_format: bool,
    /// Whether to omit custom summary for llms
    pub omit_summary: bool,
    /// Whether to omit custom summary for llms
    pub include_source_details: bool,
}

impl Default for FsFmtOpts {
    fn default() -> Self {
        FsFmtOpts {
            format: FsWriteFormat::default(),
            max_width: 100,
            show_metadata: true,
            show_permissions: false,
            show_size: true,
            show_modified: true,
            show_symlink_targets: true,
            omit_file_contents: false,
            include_dir_sections: false,
            include_tree_outline: true,
            parsable_format: false,
            omit_summary: false,
            include_source_details: true,
        }
    }
}
