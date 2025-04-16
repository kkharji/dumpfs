use clap::Parser;
use dumpml::*;
use indicatif::{ProgressBar, ProgressStyle};
use std::path::PathBuf;

/// A tool for dumping codebase information for LLMs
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
