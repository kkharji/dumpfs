use clap::Parser;
use dumpml::*;
use indicatif::{ProgressBar, ProgressStyle};
use std::path::PathBuf;

/// A tool for dumping codebase information for LLMs
///
/// dumpml analyzes a codebase and generates a structured representation
/// that can be fed to large language models (LLMs). It supports local directories,
/// individual files, and remote Git repositories.
///
/// # CLI Examples
///
/// ```bash
/// # Basic usage (current directory, output to stdout)
/// dumpml
///
/// # Scan a specific directory with output to a file
/// dumpml /path/to/project -o project_dump.md
///
/// # Scan with specific output format
/// dumpml . -o output.xml -f xml
///
/// # Filter files using ignore patterns
/// dumpml . -i "*.log,*.tmp,node_modules/*"
///
/// # Include only specific files
/// dumpml . -I "*.rs,*.toml"
///
/// # Show additional metadata in output
/// dumpml . -s -m -p
///
/// # Skip file contents, show only structure
/// dumpml . --skip-content
///
/// # Scan a remote Git repository
/// dumpml https://github.com/username/repo -o repo_dump.md
/// ```
#[derive(Parser, Debug)]
#[command(author, version, about, long_about = None)]
pub struct Cli {
    /// The input to analyze (local path or remote URL)
    #[arg(default_value = ".")]
    pub input: String,

    /// Output path for the generated dump
    #[arg(short, long)]
    pub output: Option<PathBuf>,

    /// Show verbose output
    #[arg(short, long)]
    pub verbose: bool,

    /// Disable progress reporting
    #[arg(short = 'n', long)]
    pub no_progress: bool,

    #[command(flatten)]
    pub scanner_opts: FsScannerOpts,

    #[command(flatten)]
    pub fmt_opts: FsFmtOpts,
}

/// Main function for the CLI tool. Parses command line arguments and runs the dump process.
///
/// # Example Usage from Command Line
///
/// ```bash
/// # Scan the current directory and print to stdout
/// dumpml
///
/// # Scan a specific directory with verbose output
/// dumpml /path/to/project --verbose
///
/// # Scan a GitHub repository and save output to a file
/// dumpml https://github.com/owner/repo -o output.md
///
/// # Customize scanning behavior
/// dumpml . --skip-content --max-file-size 1048576 --ignore "*.log,*.tmp"
/// ```
pub fn main() -> Result<()> {
    let mut cli = Cli::parse();
    cli.scanner_opts.post_process();
    if cli.scanner_opts.skip_content {
        cli.fmt_opts.omit_file_contents = true;
    }
    // Set up progress reporter if not disabled
    let reporter = if cli.no_progress {
        None
    } else {
        let reporter = ProgressBar::new_spinner();
        reporter.set_style(
            ProgressStyle::default_spinner()
                .template("{spinner:.green} {msg}")
                .unwrap(),
        );
        reporter.set_message("Analyzing...");
        Some(reporter)
    };

    // Create subject
    let subject = Subject::new(SubjectOpts {
        input: cli.input,
        reporter: reporter.clone(),
    })?;

    // Print info if verbose
    if cli.verbose {
        println!("Subject info:");
        println!("  Root: {:?}", subject.root);
        println!("  File: {:?}", subject.file);

        if let Some(remote) = subject.remote.as_ref() {
            println!("  Remote URL: {}", remote.url);
            println!("  Owner: {}", remote.owner);
            println!("  Name: {}", remote.name);
            println!("  Branch: {:?}", remote.branch);
            if let Some(tree) = remote.tree.as_ref() {
                println!("  Tree: {}", tree);
            }
            if let Some(blob) = remote.blob.as_ref() {
                println!("  Blob: {}", blob);
            }
        }
    }

    // Run the scan
    let output = subject.scan(cli.scanner_opts)?;

    if cli.verbose {
        println!("\nScan Finished Successfully!");
        println!("=============================");
        println!(
            "Processed: {} entries",
            output.stats.total_entries_processed()
        );

        println!("\n--- Root Node ---");
        println!("Name: {}", output.root.name);
        println!("Items in root: {}", output.root.contents.len());

        // Iterate file details (DashMap -> sort for display)
        println!("\n--- File Details (Sample) ---");
        let mut details: Vec<_> = output
            .stats
            .file_details()
            .iter()
            .map(|e| (e.key().clone(), e.value().clone()))
            .collect();
        details.sort_by(|a, b| a.0.cmp(&b.0)); // Sort by path
        for (path, detail) in details.iter().take(10) {
            // Show first 10
            println!(
                " - {}: {} lines, {} chars",
                path.display(),
                detail.lines,
                detail.chars
            );
        }
        if details.len() > 10 {
            println!("... and {} more files with details.", details.len() - 10);
        }
    }

    if let Some(r) = reporter {
        r.finish_and_clear();
    }

    // Handle output
    match cli.output {
        Some(output_path) => {
            // Save to file
            subject.llmtext_save(output_path, &output.root, cli.fmt_opts)?;
            if cli.verbose {
                println!("Dump saved successfully!");
            }
        }
        None => {
            // Print to stdout
            let mut buf = String::new();
            subject.llmtext_to(&mut buf, &output.root, cli.fmt_opts)?;
            print!("{buf}");
        }
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use tempfile::tempdir;

    /// Demonstrates basic CLI usage with default options
    #[test]
    fn test_cli_basic_usage() {
        let temp_dir = tempdir().expect("Failed to create temp directory");
        let test_file_path = temp_dir.path().join("test_file.rs");

        // Create a test file
        fs::write(
            &test_file_path,
            "fn main() {\n    println!(\"Hello, world!\");\n}\n",
        )
        .expect("Failed to write test file");

        // Create CLI with basic options (equivalent to: dumpml /path/to/temp_dir)
        let cli = Cli {
            input: temp_dir.path().to_string_lossy().to_string(),
            output: None,
            verbose: false,
            no_progress: true, // Disable progress for testing
            scanner_opts: FsScannerOpts::default(),
            fmt_opts: FsFmtOpts::default(),
        };

        // Process options like in main()
        let mut scanner_opts = cli.scanner_opts.clone();
        scanner_opts.post_process();

        // Create subject (equivalent to first part of main)
        let subject = Subject::new(SubjectOpts {
            input: cli.input,
            reporter: None,
        })
        .expect("Subject creation should succeed");

        // Run scan
        let output = subject.scan(scanner_opts).expect("Scan should succeed");

        // Verify basic output properties
        assert!(
            !output.root.contents.is_empty(),
            "Should find at least one file"
        );

        // Check if our test file is in the results
        let file_name = test_file_path
            .file_name()
            .unwrap()
            .to_string_lossy()
            .to_string();
        let details = output.stats.file_details();

        // Find our test file in the details
        let mut found = false;
        for entry in details.iter() {
            if entry.key().to_string_lossy().ends_with(&file_name) {
                found = true;
                break;
            }
        }

        assert!(found, "Test file should be found in scan results");
    }

    fn setup_test_env() -> (tempfile::TempDir, Subject) {
        let temp_dir = tempdir().expect("Failed to create temp directory");
        let test_file_path = temp_dir.path().join("test_file.rs");

        fs::write(
            &test_file_path,
            "fn main() {\n    println!(\"Hello, world!\");\n}\n",
        )
        .expect("Failed to write test file");

        let cli = Cli {
            input: temp_dir.path().to_string_lossy().to_string(),
            output: None,
            verbose: false,
            no_progress: true,
            scanner_opts: FsScannerOpts::default(),
            fmt_opts: FsFmtOpts::default(),
        };

        let subject = Subject::new(SubjectOpts {
            input: cli.input.clone(),
            reporter: None,
        })
        .expect("Subject creation should succeed");

        (temp_dir, subject)
    }

    #[test]
    fn test_markdown_output() {
        let (temp_dir, subject) = setup_test_env();
        let fmt_opts = FsFmtOpts::default();

        let cli = Cli {
            input: temp_dir.path().to_string_lossy().to_string(),
            output: None,
            verbose: false,
            no_progress: true,
            scanner_opts: FsScannerOpts::default(),
            fmt_opts,
        };

        let output = subject.scan(cli.scanner_opts).expect("Scan should succeed");

        let mut md_output = String::new();
        subject
            .llmtext_to(&mut md_output, &output.root, cli.fmt_opts.clone())
            .expect("Formatting should succeed");

        assert!(
            md_output.contains("# "),
            "Markdown output should contain headings"
        );
    }

    #[test]
    fn test_xml_output() {
        let (temp_dir, subject) = setup_test_env();
        let fmt_opts = FsFmtOpts {
            format: FsWriteFormat::Xml,
            ..FsFmtOpts::default()
        };

        let cli = Cli {
            input: temp_dir.path().to_string_lossy().to_string(),
            output: None,
            verbose: false,
            no_progress: true,
            scanner_opts: FsScannerOpts::default(),
            fmt_opts,
        };

        let output = subject.scan(cli.scanner_opts).expect("Scan should succeed");

        let mut xml_output = String::new();
        subject
            .llmtext_to(&mut xml_output, &output.root, cli.fmt_opts.clone())
            .expect("Formatting should succeed");

        assert!(
            xml_output.starts_with("<?xml"),
            "XML output should start with XML declaration"
        );
    }

    #[test]
    fn test_json_output() {
        let (temp_dir, subject) = setup_test_env();
        let fmt_opts = FsFmtOpts {
            format: FsWriteFormat::Json,
            ..FsFmtOpts::default()
        };

        let cli = Cli {
            input: temp_dir.path().to_string_lossy().to_string(),
            output: None,
            verbose: false,
            no_progress: true,
            scanner_opts: FsScannerOpts::default(),
            fmt_opts,
        };

        let output = subject.scan(cli.scanner_opts).expect("Scan should succeed");

        let mut json_output = String::new();
        subject
            .llmtext_to(&mut json_output, &output.root, cli.fmt_opts.clone())
            .expect("Formatting should succeed");

        assert!(
            json_output.starts_with("{"),
            "JSON output should start with open brace"
        );
    }

    /// Demonstrates CLI with filtering options
    #[test]
    fn test_cli_filtering_options() {
        let temp_dir = tempdir().expect("Failed to create temp directory");

        // Create test files
        fs::write(temp_dir.path().join("main.rs"), "fn main() {}\n")
            .expect("Failed to write main.rs");
        fs::write(temp_dir.path().join("lib.rs"), "pub fn hello() {}\n")
            .expect("Failed to write lib.rs");
        fs::write(temp_dir.path().join("test.log"), "Some log data\n")
            .expect("Failed to write test.log");
        fs::write(temp_dir.path().join("data.json"), "{\"key\": \"value\"}\n")
            .expect("Failed to write data.json");

        // Create a subdirectory with a file
        fs::create_dir(temp_dir.path().join("subdir")).expect("Failed to create subdirectory");
        fs::write(
            temp_dir.path().join("subdir").join("nested.rs"),
            "fn nested() {}\n",
        )
        .expect("Failed to write nested.rs");

        // Test with ignore patterns
        // CLI equivalent: dumpml /path/to/dir -i "*.log,*.json"
        let scanner_opts = FsScannerOpts {
            ignore_patterns: vec!["*.log".into(), "*.json".into()],
            ..FsScannerOpts::default()
        };

        let cli = Cli {
            input: temp_dir.path().to_string_lossy().to_string(),
            output: None,
            verbose: false,
            no_progress: true,
            scanner_opts,
            fmt_opts: FsFmtOpts::default(),
        };

        let subject = Subject::new(SubjectOpts {
            input: cli.input.clone(),
            reporter: None,
        })
        .expect("Subject creation should succeed");

        let mut scanner_opts = cli.scanner_opts.clone();
        scanner_opts.post_process();
        let output = subject.scan(scanner_opts).expect("Scan should succeed");

        // Verify that only .rs files were included
        let details = output.stats.file_details();
        let file_paths: Vec<String> = details
            .iter()
            .map(|entry| entry.key().to_string_lossy().to_string())
            .collect();

        // Count .rs, .log, and .json files
        let rs_count = file_paths
            .iter()
            .filter(|path| path.ends_with(".rs"))
            .count();
        let log_count = file_paths
            .iter()
            .filter(|path| path.ends_with(".log"))
            .count();
        let json_count = file_paths
            .iter()
            .filter(|path| path.ends_with(".json"))
            .count();

        assert!(rs_count >= 3, "Should find all .rs files"); // main.rs, lib.rs, nested.rs
        assert_eq!(log_count, 0, "Should not find .log files");
        assert_eq!(json_count, 0, "Should not find .json files");

        // Test with include patterns
        // CLI equivalent: dumpml /path/to/dir -I "*.rs"
        let scanner_opts = FsScannerOpts {
            include_patterns: vec!["*.rs".to_string()],
            ..FsScannerOpts::default()
        };

        let cli = Cli {
            input: temp_dir.path().to_string_lossy().to_string(),
            output: None,
            verbose: false,
            no_progress: true,
            scanner_opts,
            fmt_opts: FsFmtOpts::default(),
        };

        let subject = Subject::new(SubjectOpts {
            input: cli.input.clone(),
            reporter: None,
        })
        .expect("Subject creation should succeed");

        let mut scanner_opts = cli.scanner_opts.clone();
        scanner_opts.post_process();
        let output = subject.scan(scanner_opts).expect("Scan should succeed");

        // Verify that only .rs files were included
        let details = output.stats.file_details();
        let file_paths: Vec<String> = details
            .iter()
            .map(|entry| entry.key().to_string_lossy().to_string())
            .collect();

        let rs_count = file_paths
            .iter()
            .filter(|path| path.ends_with(".rs"))
            .count();
        let non_rs_count = file_paths
            .iter()
            .filter(|path| !path.ends_with(".rs"))
            .count();

        assert!(rs_count >= 3, "Should find all .rs files");
        assert_eq!(non_rs_count, 0, "Should not find non-.rs files");

        // Test with max depth
        // CLI equivalent: dumpml /path/to/dir -d 1
        let scanner_opts = FsScannerOpts {
            max_depth: Some(1),
            ..FsScannerOpts::default()
        };

        let cli = Cli {
            input: temp_dir.path().to_string_lossy().to_string(),
            output: None,
            verbose: false,
            no_progress: true,
            scanner_opts,
            fmt_opts: FsFmtOpts::default(),
        };

        let subject = Subject::new(SubjectOpts {
            input: cli.input.clone(),
            reporter: None,
        })
        .expect("Subject creation should succeed");

        let mut scanner_opts = cli.scanner_opts.clone();
        scanner_opts.post_process();
        let output = subject.scan(scanner_opts).expect("Scan should succeed");

        // Verify that no nested files were included
        let details = output.stats.file_details();
        let file_paths: Vec<String> = details
            .iter()
            .map(|entry| entry.key().to_string_lossy().to_string())
            .collect();

        let nested_count = file_paths
            .iter()
            .filter(|path| path.contains("subdir"))
            .count();
        assert_eq!(nested_count, 0, "Should not find files in subdirectories");
    }

    /// Demonstrates CLI with formatting options
    #[test]
    fn test_cli_formatting_options() {
        let temp_dir = tempdir().expect("Failed to create temp directory");
        let test_file_path = temp_dir.path().join("test_file.rs");

        // Create a test file
        fs::write(
            &test_file_path,
            "fn main() {\n    println!(\"Hello, world!\");\n}\n",
        )
        .expect("Failed to write test file");

        // Test with additional metadata
        // CLI equivalent: dumpml /path/to/dir -smpt
        let fmt_opts = FsFmtOpts {
            show_size: true,
            show_modified: true,
            show_permissions: true,
            include_tree_outline: true,
            ..Default::default()
        };
        let cli = Cli {
            input: temp_dir.path().to_string_lossy().to_string(),
            output: None,
            verbose: false,
            no_progress: true,
            scanner_opts: FsScannerOpts::default(),
            fmt_opts,
        };

        let subject = Subject::new(SubjectOpts {
            input: cli.input.clone(),
            reporter: None,
        })
        .expect("Subject creation should succeed");

        let output = subject.scan(cli.scanner_opts).expect("Scan should succeed");

        // Generate output with all metadata
        let mut all_meta_output = String::new();
        subject
            .llmtext_to(&mut all_meta_output, &output.root, cli.fmt_opts.clone())
            .expect("Formatting should succeed");

        // Check for size information in the output
        assert!(
            all_meta_output.contains("size="),
            "Output should contain file size"
        );

        // Test with omitted file content
        // CLI equivalent: dumpml /path/to/dir --skip-content
        let scanner_opts = FsScannerOpts {
            skip_content: true,
            ..Default::default()
        };

        let fmt_opts = FsFmtOpts {
            omit_file_contents: true,
            ..Default::default()
        };

        let cli = Cli {
            input: temp_dir.path().to_string_lossy().to_string(),
            output: None,
            verbose: false,
            no_progress: true,
            scanner_opts,
            fmt_opts,
        };

        let subject = Subject::new(SubjectOpts {
            input: cli.input.clone(),
            reporter: None,
        })
        .expect("Subject creation should succeed");

        let mut scanner_opts = cli.scanner_opts.clone();
        scanner_opts.post_process();
        let output = subject.scan(scanner_opts).expect("Scan should succeed");

        // Generate output without file content
        let mut no_content_output = String::new();
        subject
            .llmtext_to(&mut no_content_output, &output.root, cli.fmt_opts.clone())
            .expect("Formatting should succeed");

        // Verify that file content is not included
        assert!(
            !no_content_output.contains("fn main()"),
            "Output should not contain file content"
        );
    }

    /// Demonstrates saving output to a file
    #[test]
    fn test_cli_output_to_file() {
        let temp_dir = tempdir().expect("Failed to create temp directory");
        let test_file_path = temp_dir.path().join("test_file.rs");
        let output_path = temp_dir.path().join("output.md");

        // Create a test file
        fs::write(
            &test_file_path,
            "fn main() {\n    println!(\"Hello, world!\");\n}\n",
        )
        .expect("Failed to write test file");

        // CLI equivalent: dumpml /path/to/dir -o output.md
        let cli = Cli {
            input: temp_dir.path().to_string_lossy().to_string(),
            output: Some(output_path.clone()),
            verbose: false,
            no_progress: true,
            scanner_opts: FsScannerOpts::default(),
            fmt_opts: FsFmtOpts::default(),
        };

        let subject = Subject::new(SubjectOpts {
            input: cli.input.clone(),
            reporter: None,
        })
        .expect("Subject creation should succeed");

        let output = subject.scan(cli.scanner_opts).expect("Scan should succeed");

        // Save output to file
        subject
            .llmtext_save(&output_path, &output.root, cli.fmt_opts)
            .expect("Saving to file should succeed");

        // Verify that the file was created
        assert!(output_path.exists(), "Output file should exist");

        // Read the file content to verify
        let file_content =
            fs::read_to_string(output_path).expect("Should be able to read output file");
        assert!(!file_content.is_empty(), "Output file should not be empty");
        assert!(
            file_content.contains("test_file.rs"),
            "Output should mention test file"
        );
    }

    /// Demonstrates programmatic usage with a custom configuration
    #[test]
    fn test_programmatic_cli_usage() {
        // This test demonstrates how to use the CLI interface programmatically
        // with a custom configuration

        let temp_dir = tempdir().expect("Failed to create temp directory");

        // Create test files
        fs::write(temp_dir.path().join("main.rs"), "fn main() {}\n")
            .expect("Failed to write main.rs");
        fs::write(temp_dir.path().join("lib.rs"), "pub fn hello() {}\n")
            .expect("Failed to write lib.rs");
        fs::write(temp_dir.path().join("test.log"), "Some log data\n")
            .expect("Failed to write test.log");

        // CLI-like usage, but programmatic
        let scanner_opts = FsScannerOpts {
            ignore_patterns: vec!["*.log".to_string()],
            max_file_size_for_content: Some(1024),
            ..FsScannerOpts::default()
        };

        let fmt_opts = FsFmtOpts {
            show_size: true,
            format: FsWriteFormat::Json,
            ..FsFmtOpts::default()
        };

        // Create the subject directly
        let subject = Subject::new(SubjectOpts {
            input: temp_dir.path().to_string_lossy().to_string(),
            reporter: None,
        })
        .expect("Subject creation should succeed");

        // Scan the subject
        let output = subject.scan(scanner_opts).expect("Scan should succeed");

        // Process the output
        let mut json_output = String::new();
        subject
            .llmtext_to(&mut json_output, &output.root, fmt_opts)
            .expect("Formatting should succeed");

        // Verify JSON format
        assert!(
            json_output.starts_with("{"),
            "Output should be in JSON format"
        );

        // Verify that .log files were ignored
        let details = output.stats.file_details();
        for entry in details.iter() {
            assert!(
                !entry.key().to_string_lossy().ends_with(".log"),
                "Should not find .log files"
            );
        }
    }

    /// Helper function to demonstrate how the CLI main function works
    /// This is a simplified version of the main function for testing
    fn run_cli(cli: Cli) -> Result<String> {
        let mut scanner_opts = cli.scanner_opts.clone();
        scanner_opts.post_process();

        if scanner_opts.skip_content {
            // Update format options based on scanner options
            // This mimics the behavior in the main function
        }

        // Create subject
        let subject = Subject::new(SubjectOpts {
            input: cli.input,
            reporter: None, // Disable progress for testing
        })?;

        // Run the scan
        let output = subject.scan(scanner_opts)?;

        // Generate output to string
        let mut buffer = String::new();
        subject.llmtext_to(&mut buffer, &output.root, cli.fmt_opts)?;

        Ok(buffer)
    }

    /// Demonstrates real-world usage patterns for the CLI
    #[test]
    fn test_real_world_usage_patterns() {
        let temp_dir = tempdir().expect("Failed to create temp directory");

        // Create a simple project structure
        fs::write(temp_dir.path().join("main.rs"), "fn main() {}\n")
            .expect("Failed to write main.rs");
        fs::write(temp_dir.path().join("lib.rs"), "pub fn hello() {}\n")
            .expect("Failed to write lib.rs");
        fs::create_dir(temp_dir.path().join("src")).expect("Failed to create src directory");
        fs::write(
            temp_dir.path().join("src").join("lib.rs"),
            "pub mod utils;\n",
        )
        .expect("Failed to write src/lib.rs");
        fs::create_dir(temp_dir.path().join("tests")).expect("Failed to create tests directory");
        fs::write(
            temp_dir.path().join("tests").join("basic.rs"),
            "#[test]\nfn test_basic() {}\n",
        )
        .expect("Failed to write tests/basic.rs");

        // Pattern 1: Generate a simplified overview for quick reference
        // CLI equivalent: dumpml /path/to/project --skip-content -o overview.md
        let scanner_opts = FsScannerOpts {
            skip_content: true,
            ..FsScannerOpts::default()
        };

        let fmt_opts = FsFmtOpts {
            omit_file_contents: true,
            include_tree_outline: true,
            ..FsFmtOpts::default()
        };

        let cli = Cli {
            input: temp_dir.path().to_string_lossy().to_string(),
            output: None,
            verbose: false,
            no_progress: true,
            scanner_opts,
            fmt_opts,
        };

        let result = run_cli(cli).expect("CLI run should succeed");
        assert!(
            !result.contains("fn main()"),
            "Result should not contain file contents"
        );
        assert!(
            result.contains("Directory Outline"),
            "Result should contain tree structure"
        );

        // Pattern 2: Focus only on source code, ignore tests
        // CLI equivalent: dumpml /path/to/project -i "tests/*" -o source_only.md
        let scanner_opts = FsScannerOpts {
            ignore_patterns: vec!["tests/*".to_string()],
            ..FsScannerOpts::default()
        };

        let cli = Cli {
            input: temp_dir.path().to_string_lossy().to_string(),
            output: None,
            verbose: false,
            no_progress: true,
            scanner_opts,
            fmt_opts: FsFmtOpts::default(),
        };

        let result = run_cli(cli).expect("CLI run should succeed");
        assert!(
            !result.contains("test_basic"),
            "Result should not contain test files"
        );
        assert!(
            result.contains("main.rs"),
            "Result should contain main source file"
        );
    }
}
