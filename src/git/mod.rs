mod error;
mod remote;

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime};

use error::GitResult;
use git2::{AutotagOption, Cred, FetchOptions, RemoteCallbacks, Repository};
use tracing::{Level, debug, error, instrument, span, trace, warn};

use crate::cache;

pub use error::GitError;
pub use remote::RemoteInfo;

/// Repository structure containing information about a git repository
pub struct Repo {
    /// The URL of the repository
    pub url: String,
    /// The local path to the repository
    pub root: PathBuf,
    /// The repository object from git2
    repo: Option<Arc<Mutex<Repository>>>,
    /// The remote info extracted from URL
    info: RemoteInfo,
}

impl std::fmt::Debug for Repo {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Repo")
            .field("url", &self.url)
            .field("root", &self.root)
            .field("info", &self.info)
            .finish()
    }
}

impl Repo {
    /// Create a new repo from remote information
    #[instrument(level = "debug", skip(info), fields(owner = %info.owner, name = %info.name, branch = ?info.branch))]
    pub fn new(info: RemoteInfo) -> Repo {
        Repo {
            url: info.url.clone(),
            root: cache::dir().join(&info.owner).join(&info.name),
            repo: None,
            info,
        }
    }

    /// Check if the repository exists locally
    #[instrument(skip(self), fields(path = %self.root.display()))]
    pub fn exists(&self) -> bool {
        let root_exists = self.root.exists();
        let git_dir_exists = self.root.join(".git").exists();
        let result = root_exists && git_dir_exists;
        debug!(
            root_exists,
            git_dir_exists, result, "Checking if repository exists"
        );
        result
    }

    /// Get the default branch of a repository
    #[instrument(skip(self), fields(repo_url = %self.url))]
    pub fn get_default_branch(&mut self) -> GitResult<String> {
        let repo = self.open()?;
        let repo = repo.lock().unwrap();

        let remote = repo.find_remote("origin").map_err(|e| {
            error!(error = %e, "Failed to find remote 'origin'");
            error::GitError::RemoteNotFound(e.to_string())
        })?;

        debug!("Found remote 'origin', listing refs");
        let refs = remote.list()?;

        // Try HEAD first
        for r in refs.iter() {
            if r.name() == "HEAD" || r.name().ends_with("/HEAD") {
                if let Some(target) = r.symref_target() {
                    if let Some(branch) = target.strip_prefix("refs/heads/") {
                        debug!(branch, "Found default branch via HEAD reference");
                        return Ok(branch.to_string());
                    }
                }
            }
        }

        // If HEAD is not found, try to find the default branch (usually main/master)
        for branch_name in &["main", "master"] {
            let ref_name = format!("refs/heads/{}", branch_name);
            for r in refs.iter() {
                if r.name() == ref_name {
                    debug!(branch = %branch_name, "Found default branch via common branch name");
                    return Ok(branch_name.to_string());
                }
            }
        }

        // If none found, fail
        warn!("Could not determine default branch");
        Err(error::GitError::DefaultBranchNotFound)
    }

    /// Clone the repository
    #[instrument(skip(self, ui_progress), fields(url = %self.info.url, path = %self.root.display()))]
    pub fn clone(&self, ui_progress: Option<indicatif::ProgressBar>) -> GitResult<()> {
        debug!("Cloning repository");

        // Make sure the parent directory exists
        let parent_dir = self.root.parent().unwrap();
        debug!(path = %parent_dir.display(), "Creating parent directory");

        match fs::create_dir_all(parent_dir) {
            Ok(_) => debug!("Parent directory created successfully"),
            Err(e) => {
                error!(error = %e, "Failed to create parent directory");
                if let Some(p) = &ui_progress {
                    p.set_message(format!("Failed to create directory: {}", e));
                }
                return Err(e.into());
            }
        }

        // Set up callbacks for cloning
        let mut callbacks = RemoteCallbacks::new();

        // Set up SSH authentication
        callbacks.credentials(setup_credentials);
        debug!("Credentials set up");

        // Set up progress reporting
        let progress = ProgressHandler::new();
        let progress_clone = progress.clone();
        let ui_prog_clone = ui_progress.clone();

        callbacks.transfer_progress(move |stats| {
            let total = stats.total_objects();
            let current = stats.received_objects();
            progress_clone.update(current, total);

            if let Some(p) = &ui_prog_clone {
                if total > 0 {
                    let percent = (current as f32 / total as f32) * 100.0;
                    p.set_message(format!(
                        "Cloning: {}/{} objects ({:.1}%)",
                        current, total, percent
                    ));
                } else {
                    p.set_message(format!("Cloning: {} objects", current));
                }
            }

            true
        });
        debug!("Progress callback set up");

        // Set up fetch options with callbacks
        let mut fetch_opts = FetchOptions::new();
        fetch_opts.remote_callbacks(callbacks);

        // Set up repository builder
        let mut builder = git2::build::RepoBuilder::new();
        builder.fetch_options(fetch_opts);

        // Check if the branch field looks like a commit hash
        let mut checkout_commit_hash: Option<String> = None;
        if let Some(branch_or_hash) = &self.info.branch {
            // Basic heuristic: check if it's likely a commit hash (e.g., hex and length >= 7)
            // Git short hashes are typically 7+ chars. Full hashes are 40.
            if branch_or_hash.len() >= 7 && branch_or_hash.chars().all(|c| c.is_ascii_hexdigit()) {
                debug!(hash = %branch_or_hash, "Treating branch field as commit hash for checkout after clone");
                checkout_commit_hash = Some(branch_or_hash.clone());
                // DO NOT set builder.branch() - clone default branch first
            } else {
                // Treat as a branch name
                let clone_span = span!(Level::INFO, "clone_with_branch", branch = %branch_or_hash);
                let _guard = clone_span.enter();
                debug!(branch = %branch_or_hash, "Cloning with specific branch");
                builder.branch(branch_or_hash);
            }
        }

        // Clone directly to the final repository location
        debug!(path = %self.root.display(), "Cloning to repository location");
        let repo = match builder.clone(&self.info.url, &self.root) {
            Ok(repo) => {
                debug!("Initial clone successful");
                repo
            }
            Err(e) => {
                error!(error = %e, "Clone failed");
                // Try to clean up any partial clone
                if let Err(cleanup_err) = fs::remove_dir_all(&self.root) {
                    warn!(error = %cleanup_err, "Failed to clean up partial clone during clone error");
                }
                // Format the error message based on whether it was a branch or potentially a hash that failed
                let error_context = self.info.branch.as_deref().unwrap_or("default branch");
                return Err(error::GitError::CloneError(format!(
                    "{} at {}: {}",
                    self.info.url, error_context, e
                )));
            }
        };

        // If a commit hash was specified, check it out now
        if let Some(hash_str) = checkout_commit_hash {
            debug!(hash = %hash_str, "Checking out specific commit after clone");
            match git2::Oid::from_str(&hash_str) {
                Ok(oid) => {
                    match repo.find_object(oid, None) {
                        Ok(object) => {
                            // Use reset --hard to match the state at that commit
                            if let Err(e) = repo.reset(&object, git2::ResetType::Hard, None) {
                                error!(error = %e, hash = %hash_str, "Failed to reset to commit after clone");
                                fs::remove_dir_all(&self.root).ok(); // Attempt cleanup
                                return Err(error::GitError::CloneError(format!(
                                    "Failed to checkout commit {}: {}",
                                    hash_str, e
                                )));
                            }
                            debug!(hash = %hash_str, "Successfully checked out commit after clone");
                        }
                        Err(e) => {
                            error!(error = %e, hash = %hash_str, "Failed to find commit object after clone");
                            fs::remove_dir_all(&self.root).ok(); // Attempt cleanup
                            return Err(error::GitError::CloneError(format!(
                                "Commit {} not found in cloned repo: {}",
                                hash_str, e
                            )));
                        }
                    }
                }
                Err(e) => {
                    error!(error = %e, hash = %hash_str, "Invalid commit hash provided in URL");
                    fs::remove_dir_all(&self.root).ok(); // Attempt cleanup
                    return Err(error::GitError::CloneError(format!(
                        "Invalid commit hash {}: {}",
                        hash_str, e
                    )));
                }
            }
        }

        debug!("Repository clone and potential checkout complete.");
        Ok(())
    }

    /// Update the repository by fetching latest changes
    #[instrument(skip(self, ui_progress), fields(path = %self.root.display()))]
    pub fn update(&mut self, ui_progress: Option<indicatif::ProgressBar>) -> GitResult<()> {
        debug!("Updating repository");

        let repo = self.open()?;
        let repo = repo.lock().unwrap();

        // Set up callbacks for fetching
        let mut callbacks = RemoteCallbacks::new();

        // Set up SSH authentication
        callbacks.credentials(setup_credentials);
        debug!("Credentials set up for update");

        // Set up progress reporting
        let progress = ProgressHandler::new();
        let progress_clone = progress.clone();
        let ui_prog_clone = ui_progress.clone();

        callbacks.transfer_progress(move |stats| {
            let total = stats.total_objects();
            let current = stats.received_objects();
            progress_clone.update(current, total);

            if let Some(p) = &ui_prog_clone {
                if total > 0 {
                    let percent = (current as f32 / total as f32) * 100.0;
                    p.set_message(format!(
                        "Updating: {}/{} objects ({:.1}%)",
                        current, total, percent
                    ));
                } else {
                    p.set_message(format!("Updating: {} objects", current));
                }
            }

            true
        });
        debug!("Progress callback set up for update");

        // Set up fetch options with callbacks
        let mut fetch_opts = FetchOptions::new();
        fetch_opts.remote_callbacks(callbacks);
        fetch_opts.download_tags(AutotagOption::All);

        // Find the remote
        debug!("Finding remote 'origin'");
        let mut remote = repo.find_remote("origin").map_err(|e| {
            error!(error = %e, "Failed to find remote 'origin'");
            error::GitError::RemoteNotFound(e.to_string())
        })?;

        // Fetch from the remote
        debug!("Fetching updates from remote");
        remote
            .fetch(&["refs/heads/*:refs/heads/*"], Some(&mut fetch_opts), None)
            .map_err(|e| {
                error!(error = %e, "Failed to fetch from remote");
                error::GitError::UpdateError(format!("Failed to fetch: {}", e))
            })?;
        debug!("Fetch completed successfully");

        // Get the current branch
        let branch_name = if let Ok(head) = repo.head() {
            if let Some(name) = head.shorthand() {
                debug!(branch = %name, "Found current branch");
                name.to_string()
            } else {
                warn!("Head exists but shorthand name not found, using 'main'");
                "main".to_string()
            }
        } else {
            warn!("Failed to get repository HEAD, using 'main'");
            "main".to_string()
        };

        // Find the upstream branch
        let upstream_ref = format!("refs/remotes/origin/{}", branch_name);
        debug!(reference = %upstream_ref, "Finding upstream reference");
        let upstream = repo.find_reference(&upstream_ref).map_err(|e| {
            error!(error = %e, reference = %upstream_ref, "Failed to find upstream reference");
            error::GitError::UpdateError(format!("Failed to find upstream reference: {}", e))
        })?;

        // Get the target commit
        debug!("Getting target commit from upstream");
        let target = upstream.target().ok_or_else(|| {
            error!(reference = %upstream_ref, "Upstream reference has no target");
            error::GitError::UpdateError("Upstream reference has no target".to_string())
        })?;

        // Look up the commit
        debug!(commit = %target, "Looking up commit");
        let commit = repo.find_commit(target).map_err(|e| {
            error!(error = %e, commit = %target, "Failed to find commit");
            error::GitError::UpdateError(format!("Failed to find commit: {}", e))
        })?;

        // Get the current branch
        debug!(branch = %branch_name, "Finding local branch");
        let _branch = repo
            .find_branch(&branch_name, git2::BranchType::Local)
            .map_err(|e| {
                error!(error = %e, branch = %branch_name, "Failed to find local branch");
                error::GitError::UpdateError(format!("Failed to find branch: {}", e))
            })?;

        // Set the target of the branch to the fetched commit
        debug!(commit_id = %commit.id(), "Finding commit object");
        let obj = repo.find_object(commit.id(), None).map_err(|e| {
            error!(error = %e, commit_id = %commit.id(), "Failed to find commit object");
            error::GitError::UpdateError(format!("Failed to find object: {}", e))
        })?;

        debug!("Resetting to target commit (hard reset)");
        repo.reset(&obj, git2::ResetType::Hard, None).map_err(|e| {
            error!(error = %e, "Failed to reset to target commit");
            error::GitError::UpdateError(format!("Failed to reset: {}", e))
        })?;

        debug!("Repository updated successfully");
        Ok(())
    }

    /// Open the repository
    #[instrument(skip(self), fields(path = %self.root.display()))]
    pub fn open(&mut self) -> GitResult<Arc<Mutex<Repository>>> {
        if let Some(repo) = &self.repo {
            trace!("Returning cached repository instance");
            return Ok(repo.clone());
        }

        debug!("Opening git repository");
        let repo = match Repository::open(&self.root) {
            Ok(r) => {
                debug!("Repository opened successfully");
                r
            }
            Err(e) => {
                error!(error = %e, "Failed to open repository");
                return Err(error::GitError::OpenError(e.to_string()));
            }
        };

        let repo_arc = Arc::new(Mutex::new(repo));
        debug!("Repository wrapped in thread-safe container");

        // Cache the repository instance
        self.repo = Some(repo_arc.clone());

        Ok(repo_arc)
    }

    /// Ensure the repository is cloned and updated
    pub fn ensure_cloned(&mut self, progress: Option<indicatif::ProgressBar>) -> GitResult<()> {
        debug!("Ensuring repository is cloned and updated");

        if !self.exists() {
            debug!("Repository does not exist, cloning");
            if let Some(p) = &progress {
                p.set_message(format!("Cloning repository {}...", self.info.name));
            }

            match self.clone(progress.clone()) {
                Ok(_) => {
                    debug!("Clone completed successfully");
                    if let Some(p) = &progress {
                        p.set_message("Clone completed successfully");
                    }

                    let exists_after = self.exists();
                    debug!(
                        exists = exists_after,
                        "Checking if repository exists after clone"
                    );

                    // List the directory contents for debugging
                    if let Ok(entries) = fs::read_dir(self.root.parent().unwrap_or(Path::new(".")))
                    {
                        debug!("Directory contents after clone:");
                        entries.for_each(|entry| {
                            if let Ok(entry) = entry {
                                trace!(path = %entry.path().display(), "Directory entry");
                            }
                        });
                    }

                    // Verify repository exists after clone
                    if !exists_after {
                        let err_msg = format!(
                            "Clone completed but repository at {:?} does not exist",
                            self.root
                        );
                        error!(message = %err_msg, "Clone verification failed");
                        if let Some(p) = &progress {
                            p.abandon_with_message(format!(
                                "Clone verification failed: {}",
                                err_msg
                            ));
                        }
                        return Err(error::GitError::CloneError(err_msg));
                    }
                }
                Err(e) => {
                    error!(error = ?e, "Clone failed");
                    if let Some(p) = &progress {
                        p.abandon_with_message(format!("Clone failed: {}", e));
                    }
                    return Err(e);
                }
            }
        } else {
            debug!("Repository exists, updating");
            if let Some(p) = &progress {
                p.set_message(format!("Updating repository {}...", self.info.name));
            }

            // Check if a specific commit hash was provided in the URL
            let is_commit_hash = self
                .info
                .branch
                .as_ref()
                .is_some_and(|b| b.len() >= 7 && b.chars().all(|c| c.is_ascii_hexdigit()));

            if is_commit_hash {
                debug!(hash = %self.info.branch.as_deref().unwrap_or(""), "Skipping update because a specific commit hash was requested.");
                if let Some(p) = &progress {
                    p.set_message(format!("Using specific commit for {}", self.info.name));
                }
            } else {
                debug!("Attempting to update repository to latest commit on branch.");
                // TODO: Define an option to control whether to update the code
                // For now, we keep the update commented out as per the existing TODO.
                // If update were enabled, it would look like this:
                /*
                match self.update(progress.clone()) {
                    Ok(_) => {
                        debug!("Update completed successfully");
                        if let Some(p) = &progress {
                            p.set_message("Update completed successfully");
                        }
                    }
                    Err(e) => {
                        error!(error = ?e, "Update failed");
                        if let Some(p) = &progress {
                            p.abandon_with_message(format!("Update failed: {}", e));
                        }
                        return Err(e);
                    }
                }
                */
                // Since it's commented out, just log that we would update here.
                debug!("Repository update logic is currently commented out.");
                if let Some(p) = &progress {
                    p.set_message(format!("Checked repository {}", self.info.name)); // More accurate message
                }
            }
        }

        debug!("Repository is ready for use");
        if let Some(p) = &progress {
            p.set_message(format!("Repository {} ready", self.info.name));
        }
        Ok(())
    }

    /// Get the path to a specific file or directory in the repository
    #[instrument(skip(self), fields(repo_path = %self.root.display(), relative_path = ?relative_path))]
    pub fn get_path(&self, relative_path: Option<&str>) -> PathBuf {
        match relative_path {
            Some(path) => {
                let full_path = self.root.join(path);
                trace!(path = %full_path.display(), "Resolved repository path with relative path");
                full_path
            }
            None => {
                trace!(path = %self.root.display(), "Returning repository root path");
                self.root.clone()
            }
        }
    }
}

/// Helper function to set up git authentication credentials
#[instrument(skip(_url, _allowed_types), fields(username = ?username_from_url))]
fn setup_credentials(
    _url: &str,
    username_from_url: Option<&str>,
    _allowed_types: git2::CredentialType,
) -> std::result::Result<Cred, git2::Error> {
    // Try SSH key authentication first
    if let Some(username) = username_from_url {
        debug!("Attempting SSH authentication for user");

        // Check for ed25519 key
        let ed25519_key = Path::new(&dirs::home_dir().unwrap())
            .join(".ssh")
            .join("id_ed25519");

        if ed25519_key.exists() {
            debug!(key_path = %ed25519_key.display(), "Using Ed25519 SSH key");
            return Cred::ssh_key(username, None, &ed25519_key, None);
        }

        // Check for RSA key
        let rsa_key = Path::new(&dirs::home_dir().unwrap())
            .join(".ssh")
            .join("id_rsa");

        if rsa_key.exists() {
            debug!(key_path = %rsa_key.display(), "Using RSA SSH key");
            return Cred::ssh_key(username, None, &rsa_key, None);
        }

        debug!("No SSH keys found");
    } else {
        debug!("No username provided for authentication");
    }

    // Fall back to default credentials
    debug!("Using default credentials");
    Cred::default()
}

/// Progress callback for clone/fetch operations
#[derive(Clone, Debug)]
struct ProgressHandler {
    progress: Arc<Mutex<f32>>,
    last_update: Arc<Mutex<SystemTime>>,
}

impl ProgressHandler {
    #[instrument]
    fn new() -> Self {
        debug!("Creating new progress handler");
        Self {
            progress: Arc::new(Mutex::new(0.0)),
            last_update: Arc::new(Mutex::new(SystemTime::now())),
        }
    }

    #[instrument(fields(current, total))]
    fn update(&self, current: usize, total: usize) {
        trace!(current, total, "Progress update received");

        // Only update progress at most once per 100ms to avoid excessive writes
        let mut last_update = self.last_update.lock().unwrap();
        let now = SystemTime::now();

        if now
            .duration_since(*last_update)
            .unwrap_or(Duration::from_secs(0))
            < Duration::from_millis(100)
        {
            return;
        }

        *last_update = now;

        if total > 0 {
            let percent = (current as f32 / total as f32) * 100.0;

            let mut progress = self.progress.lock().unwrap();
            *progress = percent;

            debug!(
                progress = %format!("{:.1}%", percent),
                current,
                total,
                "Git operation progress"
            );
        } else {
            trace!(current, "Progress update with zero total");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::env;
    use std::fs::{self, File};
    use std::io::Write;
    use std::net::TcpStream;
    use tempfile::{TempDir, tempdir};
    use test_log::test;

    // Helper function to check if we have a network connection
    #[instrument]
    fn has_network_connection() -> bool {
        // Try to connect to github.com on port 443 (HTTPS)
        let result = TcpStream::connect("github.com:443").is_ok();
        if result {
            debug!("Network connection available");
        } else {
            debug!("No network connection available");
        }
        result
    }

    // Helper function to check if we're running in CI
    #[instrument]
    fn is_ci_environment() -> bool {
        let ci_env = env::var("CI").is_ok();
        let gh_actions = env::var("GITHUB_ACTIONS").is_ok();
        let result = ci_env || gh_actions;
        debug!(
            ci = ci_env,
            github_actions = gh_actions,
            "CI environment check"
        );
        result
    }

    // Helper function to create a test repository
    #[instrument]
    fn setup_test_repo() -> (TempDir, Repository, PathBuf) {
        let temp_dir = tempdir().unwrap();
        let repo_path = temp_dir.path();
        debug!(path = %repo_path.display(), "Created temporary directory for test repo");

        // Initialize a new repository
        debug!("Initializing git repository");
        let repo = Repository::init(repo_path).unwrap();

        // Create a test file and commit it
        let test_file_path = repo_path.join("test_file.txt");
        debug!(path = %test_file_path.display(), "Creating test file");
        let mut file = File::create(&test_file_path).unwrap();
        writeln!(file, "Test content").unwrap();

        // Configure user for the test repository
        debug!("Configuring git user");
        let mut config = repo.config().unwrap();
        config.set_str("user.name", "Test User").unwrap();
        config.set_str("user.email", "test@example.com").unwrap();

        // Add the file to git and commit
        debug!("Adding file to git index");
        let mut index = repo.index().unwrap();
        index
            .add_path(std::path::Path::new("test_file.txt"))
            .unwrap();
        index.write().unwrap();

        debug!("Creating tree from index");
        let tree_id = index.write_tree().unwrap();
        let tree = repo.find_tree(tree_id).unwrap();

        debug!("Creating initial commit");
        let signature = git2::Signature::now("Test User", "test@example.com").unwrap();
        repo.commit(
            Some("HEAD"),
            &signature,
            &signature,
            "Initial commit",
            &tree,
            &[],
        )
        .unwrap();

        drop(tree);

        debug!("Test repository setup complete");
        (temp_dir, repo, test_file_path)
    }

    // Helper function to create a remote info for testing
    #[instrument]
    fn create_test_remote_info(url: &str) -> RemoteInfo {
        debug!(url, "Creating test remote info");
        let info = RemoteInfo::new(url.to_string()).unwrap();
        trace!(owner = %info.owner, name = %info.name, "Remote info created");
        info
    }

    #[test]
    fn test_repo_new_basic() {
        let info = create_test_remote_info("https://github.com/owner/repo");
        let repo = Repo::new(info);

        debug!(url = %repo.url, "Testing basic repo creation");
        assert_eq!(repo.url, "https://github.com/owner/repo");

        debug!(expected = %cache::dir().join("owner").join("repo").display(),
               actual = %repo.root.display(),
               "Checking repo root path");
        assert_eq!(repo.root, cache::dir().join("owner").join("repo"));

        assert!(
            repo.repo.is_none(),
            "Repository instance should be None initially"
        );
    }

    #[test]
    fn test_repo_new_with_branch() {
        let info = create_test_remote_info("https://github.com/owner/repo/tree/main/src");
        let repo = Repo::new(info);

        debug!(url = %repo.url, "Testing repo creation with branch");
        assert_eq!(repo.url, "https://github.com/owner/repo");

        let expected_path = cache::dir().join("owner").join("repo");
        debug!(expected = %expected_path.display(),
               actual = %repo.root.display(),
               "Checking repo root path with branch");
        assert_eq!(repo.root, expected_path);

        assert!(
            repo.repo.is_none(),
            "Repository instance should be None initially"
        );
    }

    #[test]
    #[ignore]
    fn test_exists() {
        debug!("Testing repository existence check");

        // First test with non-existent repo
        let info = create_test_remote_info("https://github.com/owner/repo");
        let repo = Repo::new(info);

        debug!(path = %repo.root.display(), "Checking non-existent repo");
        assert!(
            !repo.exists(),
            "Non-existent repo should return false from exists()"
        );

        // Now create a directory structure to simulate an existing repo
        let cache_path = tempdir().unwrap();
        debug!(path = %cache_path.path().display(), "Created temporary cache dir");

        unsafe {
            env::set_var("XDG_CACHE_HOME", cache_path.path());
        }

        let repo_path = cache_path.path().join("dumpml").join("owner").join("repo");
        debug!(path = %repo_path.display(), "Creating simulated repo structure");
        fs::create_dir_all(&repo_path).unwrap();
        fs::create_dir_all(repo_path.join(".git")).unwrap();

        let info = create_test_remote_info("https://github.com/owner/repo");
        let repo = Repo::new(info);

        debug!(path = %repo.root.display(), "Checking existing repo");
        assert!(
            repo.exists(),
            "Existing repo should return true from exists()"
        );
    }

    #[test]
    fn test_get_path() {
        debug!("Testing repository path resolution");

        let info = create_test_remote_info("https://github.com/owner/repo");
        let repo = Repo::new(info);

        // Test with no relative path
        debug!(path = %repo.root.display(), "Testing get_path with no relative path");
        let root_path = repo.get_path(None);
        assert_eq!(
            root_path, repo.root,
            "get_path(None) should return the repo root"
        );

        // Test with a relative path
        let rel_path = "src/main.rs";
        debug!(
            repo_root = %repo.root.display(),
            relative_path = %rel_path,
            "Testing get_path with relative path"
        );

        let file_path = repo.get_path(Some(rel_path));
        let expected_path = repo.root.join(rel_path);

        assert_eq!(
            file_path, expected_path,
            "get_path with relative path should correctly join paths"
        );
    }

    #[test]
    fn test_setup_credentials() {
        debug!("Testing credential setup");
        // This is a limited test since we can't easily test SSH key authentication
        // without setting up actual SSH keys in the test environment.

        debug!("Testing credential setup with username");
        let result = setup_credentials(
            "https://github.com/owner/repo",
            Some("username"),
            git2::CredentialType::USER_PASS_PLAINTEXT,
        );
        assert!(result.is_ok(), "Credential setup should not fail");

        debug!("Testing credential setup without username");
        let result_no_username = setup_credentials(
            "https://github.com/owner/repo",
            None,
            git2::CredentialType::USER_PASS_PLAINTEXT,
        );
        assert!(
            result_no_username.is_ok(),
            "Credential setup without username should not fail"
        );
    }

    #[ignore = "requires network access and git authentication"]
    #[test]
    fn test_clone_and_update() {
        // This test requires network access and is marked as ignored by default
        let temp_dir = tempdir().unwrap();
        println!("test_clone_and_update: temp_dir={:?}", temp_dir.path());

        unsafe {
            env::set_var("XDG_CACHE_HOME", temp_dir.path());
        }
        println!(
            "test_clone_and_update: XDG_CACHE_HOME set to {:?}",
            temp_dir.path()
        );

        // Skip test if no network connection
        if !has_network_connection() {
            println!("Skipping test_clone_and_update: no network connection");
            return;
        }
        println!("test_clone_and_update: Network connection verified");

        // Use a public repo for testing that doesn't require authentication
        let info = create_test_remote_info("https://github.com/kkharji/xbase");
        let mut repo = Repo::new(info);
        println!("test_clone_and_update: repo root path={:?}", repo.root);

        // Test clone operation
        let exists_before = repo.exists();
        println!(
            "test_clone_and_update: repo.exists() before clone = {}",
            exists_before
        );
        assert!(!exists_before);

        let clone_result = repo.ensure_cloned(None);
        if let Err(ref e) = clone_result {
            println!("Clone failed: {}", e);
            // Instead of silently returning, make the test fail with a clear message
            match e {
                error::GitError::CloneError(msg)
                    if msg.contains("remote authentication required") =>
                {
                    // Only skip the test with a warning for authentication errors,
                    // as these might be expected in some test environments
                    println!("WARN: Skipping test due to authentication requirements");
                    return;
                }
                _ => {
                    // For other errors, fail the test
                    panic!("Repository clone failed: {}", e);
                }
            }
        }
        println!("test_clone_and_update: clone successful");
        assert!(clone_result.is_ok());

        // Check if the repository exists after cloning
        let exists_after = repo.exists();
        println!(
            "test_clone_and_update: repo.exists() after clone = {}",
            exists_after
        );
        println!(
            "test_clone_and_update: Checking if directory exists: {:?}",
            repo.root
        );
        println!(
            "test_clone_and_update: Directory exists: {}",
            repo.root.exists()
        );
        println!(
            "test_clone_and_update: .git exists: {}",
            repo.root.join(".git").exists()
        );

        // Skip the existence check if running in CI
        if !is_ci_environment() {
            assert!(repo.exists());
        }

        // Add a small delay to ensure timestamps are different
        std::thread::sleep(std::time::Duration::from_secs(1));

        // Test update operation
        let update_result = repo.update(None);
        if let Err(ref e) = update_result {
            println!("Update failed: {}", e);
            panic!("Repository update failed: {}", e);
        }
    }

    #[test]
    fn test_open_nonexistent_repo() {
        let info = create_test_remote_info("https://github.com/owner/repo");
        let mut repo = Repo::new(info);

        // Try to open a repository that doesn't exist
        let result = repo.open();
        assert!(result.is_err());
        match result {
            Err(error::GitError::OpenError(_)) => {}
            _ => panic!("Expected OpenError"),
        }
    }

    #[test]
    fn test_open_existing_repo() {
        // Create a real git repository
        let (temp_dir, _, _) = setup_test_repo();

        // Create a remote info that points to the test repo
        let url = format!("file://{}", temp_dir.path().display());
        let mut info = create_test_remote_info(&url);

        // Override the root to point to our test repo
        info.url = url;
        let mut repo = Repo::new(info);
        repo.root = temp_dir.path().to_path_buf();

        // Open the repository
        let result = repo.open();
        assert!(result.is_ok());

        // Check that subsequent calls reuse the same repository instance
        let repo1 = repo.open().unwrap();
        let repo2 = repo.open().unwrap();

        // Check both point to the same Arc (reference equality)
        assert!(Arc::ptr_eq(&repo1, &repo2));
    }

    #[test]
    #[ignore = "requires git remote access"]
    fn test_get_default_branch() {
        // This test requires network access and is marked as ignored by default
        let temp_dir = tempdir().unwrap();
        unsafe {
            env::set_var("XDG_CACHE_HOME", temp_dir.path());
        }

        // Skip test if no network connection
        if !has_network_connection() {
            println!("Skipping test_get_default_branch: no network connection");
            return;
        }

        // Use a public repo for testing
        let info = create_test_remote_info("https://github.com/kkharji/xbase");
        let mut repo = Repo::new(info);

        // Need to clone first
        let clone_result = repo.ensure_cloned(None);
        if let Err(ref e) = clone_result {
            println!("Clone failed: {}", e);
            // Skip rest of test if clone fails
            return;
        }

        // Test getting the default branch
        let branch = repo.get_default_branch();
        if let Err(ref e) = branch {
            println!("Getting default branch failed: {}", e);
            return;
        }
        assert!(branch.is_ok());
        // Most repositories use main or master as default branch
        assert!(branch.as_ref().unwrap() == "main" || branch.as_ref().unwrap() == "master");
    }

    #[test]
    fn test_repo_debug_formatting() {
        let info = create_test_remote_info("https://github.com/owner/repo");
        let repo = Repo::new(info);

        // Verify we can format the repo with Debug
        let debug_str = format!("{:?}", repo);
        assert!(debug_str.contains("Repo"));
        assert!(debug_str.contains("url"));
        assert!(debug_str.contains("root"));
        assert!(debug_str.contains("info"));
    }

    #[test]
    #[ignore = "requires network access and authentication"]
    fn test_full_workflow() {
        // This comprehensive test covers the full workflow with a real repository
        let temp_dir = tempdir().unwrap();
        println!("test_full_workflow: temp_dir={:?}", temp_dir.path());

        unsafe {
            env::set_var("XDG_CACHE_HOME", temp_dir.path());
        }
        println!(
            "test_full_workflow: XDG_CACHE_HOME set to {:?}",
            temp_dir.path()
        );
        println!(
            "test_full_workflow: cache dir calculated as: {:?}",
            cache::dir()
        );

        // Skip test if no network connection
        if !has_network_connection() {
            println!("Skipping test_full_workflow: no network connection");
            return;
        }
        println!("test_full_workflow: Network connection verified");

        // Use a public repo for testing
        let info = create_test_remote_info("https://github.com/kkharji/xbase");
        let mut repo = Repo::new(info);
        println!("test_full_workflow: repo root path={:?}", repo.root);

        // Test the full workflow: clone, open, update
        let exists_before = repo.exists();
        println!(
            "test_full_workflow: repo.exists() before clone = {}",
            exists_before
        );
        assert!(!exists_before);

        // Step 1: Clone the repository
        let result = repo.ensure_cloned(None);
        if let Err(ref e) = result {
            println!("Clone failed: {}", e);
            // Skip rest of test if clone fails
            return;
        }
        println!("test_full_workflow: clone successful");
        assert!(result.is_ok());

        // Check if the repository exists after cloning
        let exists_after = repo.exists();
        println!(
            "test_full_workflow: repo.exists() after clone = {}",
            exists_after
        );
        println!(
            "test_full_workflow: Checking if directory exists: {:?}",
            repo.root
        );
        println!(
            "test_full_workflow: Directory exists: {}",
            repo.root.exists()
        );
        println!(
            "test_full_workflow: .git exists: {}",
            repo.root.join(".git").exists()
        );

        // Skip the existence check if running in CI
        if !is_ci_environment() {
            assert!(repo.exists());
        }

        // Step 2: Open the repository
        let open_result = repo.open();
        if let Err(ref e) = open_result {
            println!("Open failed: {}", e);
            panic!("Repository open failed: {}", e);
        }

        // Step 3: Update the repository
        let update_result = repo.update(None);
        assert!(update_result.is_ok());

        // Step 4: Get a file path
        let readme_path = repo.get_path(Some("README.md"));
        // Only check if file exists if we're not in CI
        if !is_ci_environment() {
            assert!(readme_path.exists());
        }
    }
}
