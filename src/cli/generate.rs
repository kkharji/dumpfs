use super::util;
use crate::{Error, Result, Subject, SubjectOpts, fs};
use clap::Parser;
use indicatif::{ProgressBar, ProgressStyle};
use std::path::PathBuf;

/// Main Interface to parse paths or urls
#[derive(Parser, Debug)]
pub struct Generate {
    /// The input to analyze (local path or remote URL)
    #[arg(default_value = ".")]
    input: String,

    /// Output path for the generated dump
    #[arg(short, long)]
    output: Option<PathBuf>,

    /// Show verbose output
    #[arg(short, long)]
    verbose: bool,

    /// Disable progress reporting
    #[arg(short = 'n', long)]
    no_progress: bool,

    #[command(flatten)]
    scanner_opts: fs::FsScannerOpts,

    #[command(flatten)]
    fmt_opts: fs::FsFmtOpts,

    /// Copy the output to the system clipboard
    #[arg(short, long)]
    clip: bool,

    /// Print the output directly to standard output
    #[arg(long)]
    stdout: bool,

    /// Whether to omit report
    #[arg(long, default_value_t = false)]
    omit_report: bool,

    /// Number of files to show in the report (-1 to show all)
    #[arg(long, default_value_t = 15)]
    report_file_items: isize,

    // --- Internal State (Not Clap Args) ---
    #[clap(skip)]
    subject: Option<Subject>,
}

impl Generate {
    pub fn run(mut self) -> Result<()> {
        self.scanner_opts.post_process();

        let reporter = self.init_reporter();
        self.init_subject(reporter)?;

        let scan_output = self.run_scan()?;
        self.print_report(&scan_output)?;

        self.generate_output_buffer(&scan_output)?;

        Ok(())
    }

    /// Initializes the progress reporter if not disabled.
    fn init_reporter(&self) -> Option<ProgressBar> {
        if self.no_progress {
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
        }
    }

    /// Initializes the `Subject` based on the input and reporter.
    fn init_subject(&mut self, reporter: Option<ProgressBar>) -> Result<()> {
        self.subject = Some(Subject::new(SubjectOpts {
            input: self.input.clone(),
            reporter,
        })?);
        if self.verbose {
            if let Some(subject) = &self.subject {
                println!("{subject}")
            }
        }
        Ok(())
    }

    /// Runs the file system scan.
    fn run_scan(&self) -> Result<fs::FsScanOutput> {
        let subject = self
            .subject
            .as_ref()
            .ok_or_else(|| Error::Config("Subject not initialized before scan".to_string()))?;
        subject.scan(self.scanner_opts.clone()) // Clone opts for scan
    }

    /// Prints the scan report to the console if not omitted.
    fn print_report(&self, output: &fs::FsScanOutput) -> Result<()> {
        if !self.omit_report {
            let subject = self
                .subject
                .as_ref()
                .ok_or_else(|| Error::Config("Subject not initialized for report".to_string()))?;
            let model_name = self.scanner_opts.model.map(|m| m.to_string());

            match output.stats.format_report(fs::FsScanReportOpts {
                duration: &output.duration,
                root_path: &subject.root,
                root_title: output.root.title(),
                model_name,
                top_n: self.report_file_items,
                format: fs::FsScanReportFormat::Console,
            }) {
                Ok(report_string) => println!("{}", report_string),
                Err(e) => eprintln!("Failed to generate scan report: {}", e),
            }
        }
        Ok(())
    }

    /// Generates the formatted output string if needed.
    fn generate_output_buffer(&self, output: &fs::FsScanOutput) -> Result<()> {
        if !(self.stdout || self.clip || self.output.is_some()) {
            return Ok(());
        }

        let mut buffer = String::new();

        output.llmtext_to(&mut buffer, self.fmt_opts.clone())?;

        if self.stdout {
            println!("{}", buffer);
        }

        if self.clip {
            match util::copy_to_clipboard(&buffer) {
                Ok(_) => {
                    if self.verbose {
                        eprintln!("Output copied to clipboard successfully.");
                    }
                }
                Err(e) => eprintln!("Failed to copy output to clipboard: {}", e),
            }
        }

        if let Some(ref path) = self.output.as_ref().map(|p| {
            let ext = self.fmt_opts.format.extension();
            p.extension()
                .is_none()
                .then(|| p.with_extension(ext))
                .unwrap_or_else(|| p.clone()) // Clone path if extension exists
        }) {
            std::fs::write(path, buffer).map_err(Error::Io)?; // Wrap IO error
            if self.verbose {
                println!("Dump saved successfully to: {}", path.display());
            }
        }

        Ok(())
    }
}
