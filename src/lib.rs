pub mod cache;
pub mod error;
mod git;
pub mod remote;
pub mod scanner;
pub mod subject;

pub use error::*;
use scanner::{ScanData, ScanStats, Scanner};
use subject::Subject;

pub struct DumpMLOpts {
    pub input: String,
}

/// Main Struct for Public api
pub struct DumpML {
    subject: subject::Subject,
}

impl DumpML {
    pub fn new(opts: DumpMLOpts) -> Result<Self> {
        let mut subject = Subject::new(opts.input)?;

        // Ensure the repository is cloned if it's a remote repository
        if subject.remote.is_some() {
            subject.ensure_repo_cloned()?;
        }

        Ok(Self { subject })
    }

    pub fn scan(&self) -> Result<(ScanData, ScanStats)> {
        let scanner = Scanner {
            root: &self.subject.root,
            progress: None,
            remote: self.subject.remote.as_ref(),
            stats: Default::default(),
        };
        // scanner.scan()
        todo!()
    }

    pub fn subject(&self) -> &Subject {
        &self.subject
    }
}
