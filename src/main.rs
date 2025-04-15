use dumpml::*;
use indicatif::{ProgressBar, ProgressStyle};

pub fn main() -> Result<()> {
    // Example usage
    let args: Vec<String> = std::env::args().collect();
    let input = args.get(1).cloned().unwrap_or_else(|| ".".to_string());

    let reporter = ProgressBar::new_spinner();
    reporter.set_style(
        ProgressStyle::default_spinner()
            .template("{spinner:.green} {msg}")
            .unwrap(),
    );

    reporter.set_message("Analyzing...");

    let mut subject = Subject::new(SubjectOpts {
        input,
        reporter: Some(reporter.clone()),
        // ..Default::default()
    })?;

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

    let output = subject.scan(FsScannerOpts {
        ..Default::default()
    })?;

    println!("\nScan Finished Successfully!");
    println!("=============================");
    // Access stats directly (read atomics)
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

    reporter.finish_and_clear();

    subject.save_fs_node("/tmp/test-format.md", &output.root, FsFmtOpts::default())?;

    Ok(())
}
