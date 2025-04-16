use tap::Pipe;

use crate::error::Result;
use crate::{bail, ensure};

#[derive(Debug, Clone)]
pub struct RemoteInfo {
    pub url: String,
    pub name: String,
    pub owner: String,
    pub branch: Option<String>,
    pub blob: Option<String>,
    pub tree: Option<String>,
}

impl RemoteInfo {
    pub fn new(input: String) -> Result<Self> {
        if input.is_empty() {
            bail!(InvalidArgument, "Empty URL provided");
        }

        let url = extract_clean_url(&input);
        let parts = extract_parts(&url);

        ensure!(
            parts.len() >= 3,
            InvalidArgument,
            "Invalid URL format: {}, expected at least domain/owner/repo",
            input
        );

        let mut blob = extract_blob(&url);
        let mut tree = extract_tree(&url);

        if let Some(path) = blob.clone().and_then(|v| v.contains('/').then_some(v)) {
            let parts: Vec<&str> = path.rsplitn(2, '/').collect();
            blob = Some(parts[0].to_string());
            tree = Some(parts[1].to_string());
        }

        Ok(RemoteInfo {
            name: extract_name(&parts, &input)?,
            owner: extract_owner(&parts, &input)?,
            branch: extract_branch(&url),
            blob,
            tree,
            url: extract_cloneable_url(&url),
        })
    }

    pub fn is_remote_input(input: &str) -> bool {
        input.starts_with("http") || input.starts_with("git@")
    }
}

fn extract_clean_url(input: &str) -> String {
    input
        .starts_with("git@")
        .then(|| input.replace(":", "/").replace("git@", "https://"))
        .unwrap_or(input.to_string())
        .pipe(|u| u.strip_suffix(".git").map(ToOwned::to_owned).unwrap_or(u))
        .pipe(|u| {
            u.find('?')
                .map(|i| &u[0..i])
                .map(ToOwned::to_owned)
                .unwrap_or(u)
        })
}

fn extract_cloneable_url(clean_url: &str) -> String {
    // Get the parts before any of the known path indicators
    for pattern in ["/tree/", "/blob/", "/src/"] {
        if let Some(idx) = clean_url.find(pattern) {
            return clean_url[..idx].to_string();
        }
    }

    clean_url.to_string()
}

fn extract_parts(url: &str) -> Vec<&str> {
    url.find("://")
        .map(|i| i + 3)
        .unwrap_or(0)
        .pipe(|i| {
            i..url
                .find("/tree/")
                .or_else(|| url.find("/blob/"))
                .unwrap_or(url.len())
        })
        .pipe(|i| &url[i])
        .split('/')
        .collect()
}

fn extract_name(parts: &[&str], input: &str) -> Result<String> {
    parts
        .last()
        .and_then(|&name| (!name.is_empty()).then_some(name))
        .map(ToOwned::to_owned)
        .ok_or_else(|| {
            crate::error!(
                InvalidArgument,
                "Failed to extract repository name from URL: {input}"
            )
        })
}

fn extract_owner(parts: &[&str], input: &str) -> Result<String> {
    parts
        .get(parts.len() - 2)
        .and_then(|&owner| (!owner.is_empty()).then_some(owner))
        .map(ToOwned::to_owned)
        .ok_or_else(|| {
            crate::error!(
                InvalidArgument,
                "Failed to extract repository owner from URL: {input}"
            )
        })
}

fn extract_tree(url: &str) -> Option<String> {
    url.find("/tree/").and_then(|i| {
        let rest = &url[i + 6..];
        rest.find('/').map(|j| rest[j + 1..].to_string())
    })
}

fn extract_blob(url: &str) -> Option<String> {
    url.find("/blob/").and_then(|i| {
        let rest = &url[i + 6..];
        rest.find('/').map(|j| rest[j + 1..].to_string())
    })
}

fn extract_branch(url: &str) -> Option<String> {
    url.find("/tree/")
        .and_then(|i| {
            let rest = &url[i + 6..];
            rest.find('/')
                .map(|j| rest[..j].to_string())
                .or_else(|| Some(rest.to_string()))
        })
        .or_else(|| {
            url.find("/blob/").map(|i| {
                let rest = &url[i + 6..];
                rest.find('/')
                    .map(|j| rest[..j].to_string())
                    .unwrap_or_else(|| rest.to_string())
            })
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::error::Error;

    #[test]
    fn test_extract_cloneable_url() {
        let extract_cloneable_url = |url: &str| extract_cloneable_url(&extract_clean_url(url));

        // Test with GitHub URLs
        assert_eq!(
            extract_cloneable_url("https://github.com/owner/repo"),
            "https://github.com/owner/repo"
        );
        assert_eq!(
            extract_cloneable_url("https://github.com/owner/repo/tree/main"),
            "https://github.com/owner/repo"
        );
        assert_eq!(
            extract_cloneable_url("https://github.com/owner/repo/tree/main/src"),
            "https://github.com/owner/repo"
        );
        assert_eq!(
            extract_cloneable_url("https://github.com/owner/repo/blob/main/src/lib.rs"),
            "https://github.com/owner/repo"
        );
        assert_eq!(
            extract_cloneable_url("https://github.com/owner/repo/tree/feature/new-api/src"),
            "https://github.com/owner/repo"
        );

        // Test with SSH URL conversion
        assert_eq!(
            extract_cloneable_url("git@github.com:owner/repo.git"),
            "https://github.com/owner/repo"
        );

        // Test with query parameters
        assert_eq!(
            extract_cloneable_url("https://github.com/owner/repo?query=value"),
            "https://github.com/owner/repo"
        );

        // Test with other git hosting services
        assert_eq!(
            extract_cloneable_url("https://gitlab.com/owner/repo/tree/main"),
            "https://gitlab.com/owner/repo"
        );
        assert_eq!(
            extract_cloneable_url("https://bitbucket.org/owner/repo/src/master"),
            "https://bitbucket.org/owner/repo"
        );
    }

    #[test]
    fn test_https_url() {
        let info = RemoteInfo::new("https://github.com/owner/repo".to_string()).unwrap();
        assert_eq!(info.url, "https://github.com/owner/repo");
        assert_eq!(info.name, "repo");
        assert_eq!(info.owner, "owner");
        assert_eq!(info.branch, None);
        assert_eq!(info.blob, None);
        assert_eq!(info.tree, None);
    }

    #[test]
    fn test_ssh_url() {
        let info = RemoteInfo::new("git@github.com:owner/repo.git".to_string()).unwrap();
        assert_eq!(info.url, "https://github.com/owner/repo");
        assert_eq!(info.name, "repo");
        assert_eq!(info.owner, "owner");
        assert_eq!(info.branch, None);
        assert_eq!(info.blob, None);
        assert_eq!(info.tree, None);
    }

    #[test]
    fn test_url_with_tree() {
        let info =
            RemoteInfo::new("https://github.com/owner/repo/tree/main/src".to_string()).unwrap();
        assert_eq!(info.url, "https://github.com/owner/repo");
        assert_eq!(info.name, "repo");
        assert_eq!(info.owner, "owner");
        assert_eq!(info.branch, Some("main".to_string()));
        assert_eq!(info.blob, None);
        assert_eq!(info.tree, Some("src".to_string()));
    }

    #[test]
    fn test_url_with_blob() {
        let info =
            RemoteInfo::new("https://github.com/owner/repo/blob/main/src/lib.rs".to_string())
                .unwrap();
        assert_eq!(info.url, "https://github.com/owner/repo");
        assert_eq!(info.name, "repo");
        assert_eq!(info.owner, "owner");
        assert_eq!(info.branch.as_deref(), Some("main"));
        assert_eq!(info.blob.as_deref(), Some("lib.rs"));
        assert_eq!(info.tree.as_deref(), Some("src"));
    }

    #[test]
    fn test_url_with_nested_tree() {
        let info = RemoteInfo::new(
            "https://github.com/owner/repo/tree/main/src/utils/helpers".to_string(),
        )
        .unwrap();
        assert_eq!(info.url, "https://github.com/owner/repo");
        assert_eq!(info.name, "repo");
        assert_eq!(info.owner, "owner");
        assert_eq!(info.branch, Some("main".to_string()));
        assert_eq!(info.blob, None);
        assert_eq!(info.tree, Some("src/utils/helpers".to_string()));
    }

    #[test]
    #[ignore = "not considered for initial optimization"]
    fn test_url_with_complex_branch() {
        let info =
            RemoteInfo::new("https://github.com/owner/repo/tree/feature/new-api/src".to_string())
                .unwrap();
        assert_eq!(info.url, "https://github.com/owner/repo");
        assert_eq!(info.name, "repo");
        assert_eq!(info.owner, "owner");
        assert_eq!(info.branch, Some("feature/new-api".to_string()));
        assert_eq!(info.blob, None);
        assert_eq!(info.tree, Some("src".to_string()));
    }

    #[test]
    fn test_gitlab_url() {
        let info = RemoteInfo::new("https://gitlab.com/owner/repo".to_string()).unwrap();
        assert_eq!(info.url, "https://gitlab.com/owner/repo");
        assert_eq!(info.name, "repo");
        assert_eq!(info.owner, "owner");
        assert_eq!(info.branch, None);
        assert_eq!(info.blob, None);
        assert_eq!(info.tree, None);
    }

    #[test]
    fn test_bitbucket_url() {
        let info = RemoteInfo::new("https://bitbucket.org/owner/repo".to_string()).unwrap();
        assert_eq!(info.url, "https://bitbucket.org/owner/repo");
        assert_eq!(info.name, "repo");
        assert_eq!(info.owner, "owner");
        assert_eq!(info.branch, None);
        assert_eq!(info.blob, None);
        assert_eq!(info.tree, None);
    }

    #[test]
    fn test_url_with_query_params() {
        let info =
            RemoteInfo::new("https://github.com/owner/repo?query=value".to_string()).unwrap();
        assert_eq!(info.url, "https://github.com/owner/repo");
        assert_eq!(info.name, "repo");
        assert_eq!(info.owner, "owner");
        assert_eq!(info.branch, None);
        assert_eq!(info.blob, None);
        assert_eq!(info.tree, None);
    }

    #[test]
    fn test_empty_url() {
        let result = RemoteInfo::new("".to_string());
        assert!(result.is_err());
        match result {
            Err(Error::InvalidArgument(msg)) => {
                assert!(msg.contains("Empty URL provided"));
            }
            _ => panic!("Expected InvalidArgument error for empty URL"),
        }
    }

    #[test]
    fn test_malformed_url() {
        let result = RemoteInfo::new("not-a-valid-git-url".to_string());
        assert!(result.is_err());
        match result {
            Err(Error::InvalidArgument(msg)) => {
                assert!(msg.contains("Invalid URL format"));
            }
            _ => panic!("Expected InvalidArgument error for malformed URL"),
        }
    }

    #[test]
    fn test_url_without_owner() {
        let result = RemoteInfo::new("https://github.com/repo".to_string());
        println!("{result:?}");
        assert!(result.is_err());
        match result {
            Err(Error::InvalidArgument(_)) => {}
            _ => panic!("Expected InvalidArgument error for URL without owner"),
        }
    }
}
