use dumpml::*;

pub fn main() -> Result<()> {
    let input = "/home/user/.cache/dumpml/mozilla/gecko-dev/";

    let subject = Subject::new(SubjectOpts {
        input: input.into(),
        ..Default::default()
    })?;

    let _ = subject.scan(FsScannerOpts {
        ..Default::default()
    })?;

    Ok(())
}
