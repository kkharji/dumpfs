use dumpml::*;
use indicatif::{ProgressBar, ProgressStyle};

pub fn main() -> Result<()> {
    let input = "/home/user/.cache/dumpml/mozilla/gecko-dev/";
    let reporter = ProgressBar::new_spinner();
    reporter.set_style(
        ProgressStyle::default_spinner()
            .template("{spinner:.green} {msg}")
            .unwrap(),
    );

    let subject = Subject::new(SubjectOpts {
        input: input.into(),
        reporter: Some(reporter),
    })?;

    let scan = subject.scan(FsScannerOpts {
        ..Default::default()
    })?;

    subject.llmtext_save(
        "/tmp/gecko-dev",
        &scan.root,
        FsFmtOpts {
            ..Default::default()
        },
    )?;

    Ok(())
}
