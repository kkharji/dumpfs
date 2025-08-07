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
        // scan_output.root.contents.iter_mut().for_each(|node| {
        //     let FsNode::File(file) = node else { return };
        //     if file.path.extension() != Some("rs".as_ref()) {
        //         return;
        //     }
        //     if let Some(content) = file.content.as_mut() {
        //         // Remove test module from content
        //         if let Some(start_pos) = content.find("#[cfg(test)]") {
        //             if let Some(mod_pos) = content[start_pos..].find("mod tests") {
        //                 let mod_start = start_pos + mod_pos;
        //                 if let Some(open_brace) = content[mod_start..].find('{') {
        //                     let open_brace_pos = mod_start + open_brace;
        //                     let mut brace_count = 1;
        //                     let mut end_pos = open_brace_pos + 1;
        //
        //                     while brace_count > 0 && end_pos < content.len() {
        //                         if content.as_bytes()[end_pos] == b'{' {
        //                             brace_count += 1;
        //                         } else if content.as_bytes()[end_pos] == b'}' {
        //                             brace_count -= 1;
        //                         }
        //                         end_pos += 1;
        //                     }
        //
        //                     if brace_count == 0 {
        //                         let test_module = &content[start_pos..end_pos];
        //                         *content = content.replace(test_module, "");
        //                     }
        //                 }
        //             }
        //         }
        //     }
        // });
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
            if p.extension().is_none() {
                p.with_extension(ext)
            } else {
                p.clone()
            } // Clone path if extension exists
        }) {
            std::fs::write(path, buffer).map_err(Error::Io)?; // Wrap IO error
            if self.verbose {
                println!("Dump saved successfully to: {}", path.display());
            }
        }

        Ok(())
    }
}
