use crate::ensure;
use crate::error::Result;
use crate::git::Repo;
use crate::remote::RemoteInfo;
use std::path::PathBuf;

#[derive(Debug, Default)]
pub struct Subject {
    pub root: PathBuf,
    pub remote: Option<RemoteInfo>,
    pub file: Option<String>,
    pub repo: Option<Repo>,
}

impl Subject {
    /// Create a new Subject from an input path or URL
    pub fn new(input: String) -> Result<Self> {
        if RemoteInfo::is_supported(&input) {
            let remote_info = RemoteInfo::new(input)?;
            let repo = Repo::new(remote_info.clone());

            return Ok(Subject {
                root: repo.root.clone(),
                file: remote_info.blob.clone(),
                remote: Some(remote_info),
                repo: Some(repo),
            });
        }

        let path = PathBuf::from(&input);

        ensure!(path.exists(), PathNotFound, "{}", path.display());

        Ok(Subject {
            root: path
                .is_dir()
                .then_some(path.as_path())
                .or_else(|| path.parent())
                .map(PathBuf::from)
                .unwrap_or_else(|| PathBuf::from(".")),
            file: path
                .is_file()
                .then(|| path.file_name().map(|f| f.to_string_lossy().to_string()))
                .flatten(),
            repo: None,
            ..Default::default()
        })
    }

    /// Ensure the repository is cloned and up to date
    pub fn ensure_repo_cloned(&mut self) -> Result<()> {
        if let Some(repo) = &mut self.repo {
            repo.ensure_cloned()?;
            if !repo.exists() {
                self.root = repo.root.clone();
            }
        }

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cache;
    use std::fs;

    #[test]
    fn test_subject_with_remote_url() {
        // Create a temporary directory for testing
        let temp_dir = tempfile::tempdir().unwrap();
        let cache_path = temp_dir.path();
        unsafe { std::env::set_var("XDG_CACHE_HOME", cache_path) };

        // Create a subject with a remote URL
        let subject = Subject::new("https://github.com/owner/repo".to_string())
            .expect("Subject creation should succeed");

        // Check that the subject has the expected properties
        assert!(subject.remote.is_some());
        let remote = subject.remote.unwrap();
        assert_eq!(remote.owner.as_str(), "owner");
        assert_eq!(remote.name.as_str(), "repo");

        // Check that the cache directory was created
        let expected_path = cache_path.join(format!("{}/owner/repo", cache::prefix()));
        assert_eq!(subject.root, expected_path);

        // Cleanup
        temp_dir.close().unwrap();
    }

    #[test]
    fn test_subject_with_local_path() {
        // Create a temporary directory for testing
        let temp_dir = tempfile::tempdir().unwrap();
        let file_path = temp_dir.path().join("test_file.txt");

        // Create a test file
        fs::write(&file_path, "test content").unwrap();

        // Create a subject with a local file path
        let subject = Subject::new(file_path.to_string_lossy().to_string())
            .expect("Subject creation should succeed");

        // Check that the subject has the expected properties
        assert!(subject.remote.is_none());
        assert_eq!(subject.root, temp_dir.path());
        assert_eq!(subject.file, Some("test_file.txt".to_string()));

        // Cleanup
        temp_dir.close().unwrap();
    }

    #[test]
    fn test_subject_with_nonexistent_path() {
        // Try to create a subject with a path that doesn't exist
        let result = Subject::new("/path/that/does/not/exist".to_string());

        // Check that we get a PathNotFound error
        assert!(result.is_err());
        match result {
            Err(crate::error::Error::PathNotFound(_)) => {}
            _ => panic!("Expected PathNotFound error"),
        }
    }

    #[test]
    fn test_subject_with_malformed_url() {
        // Create a temporary directory for testing
        let temp_dir = tempfile::tempdir().unwrap();
        let cache_path = temp_dir.path();
        unsafe { std::env::set_var("XDG_CACHE_HOME", cache_path) };

        // Try to create a subject with a malformed URL (missing owner)
        let result = Subject::new("https://github.com/malformed".to_string());

        // Check that we get an InvalidArgument error
        assert!(result.is_err());
        match result {
            Err(crate::error::Error::InvalidArgument(_)) => {}
            _ => panic!("Expected InvalidArgument error"),
        }
    }
}
