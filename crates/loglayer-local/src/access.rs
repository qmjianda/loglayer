//! 本地访问控制：Bearer 令牌、只读模式与允许根目录白名单。

use std::env;
use std::path::{Component, Path, PathBuf};

const READ_ONLY_BLOCKED: &[(&str, &str)] = &[
    ("POST", "/api/export_logs"),
    ("PUT", "/api/workspace/state"),
    ("PUT", "/api/workspace/files"),
    ("POST", "/api/workspace/files/remove"),
    ("POST", "/api/save_workspace_config"),
    ("POST", "/api/toggle_bookmark"),
    ("POST", "/api/clear_bookmarks"),
    ("POST", "/api/update_bookmark_comment"),
    ("POST", "/api/cache_config"),
    ("POST", "/api/cache/clear"),
];

#[derive(Debug, Clone, Default)]
pub struct AccessPolicy {
    pub token: Option<String>,
    pub read_only: bool,
    pub allowed_roots: Vec<PathBuf>,
    pub generated_token: bool,
}

fn truthy_env(name: &str) -> bool {
    matches!(
        env::var(name)
            .unwrap_or_default()
            .trim()
            .to_ascii_lowercase()
            .as_str(),
        "1" | "true" | "yes" | "on"
    )
}

pub fn is_loopback_host(host: &str) -> bool {
    let value = host.trim().to_ascii_lowercase();
    if value == "localhost" {
        return true;
    }
    let value = value
        .strip_prefix('[')
        .and_then(|s| s.strip_suffix(']'))
        .unwrap_or(&value);
    value.parse::<std::net::IpAddr>().map(|ip| ip.is_loopback()).unwrap_or(false)
}

fn base64_url(bytes: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
    let mut out = String::new();
    for chunk in bytes.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = chunk.get(1).copied().unwrap_or(0) as u32;
        let b2 = chunk.get(2).copied().unwrap_or(0) as u32;
        let n = (b0 << 16) | (b1 << 8) | b2;
        out.push(TABLE[((n >> 18) & 63) as usize] as char);
        out.push(TABLE[((n >> 12) & 63) as usize] as char);
        if chunk.len() > 1 {
            out.push(TABLE[((n >> 6) & 63) as usize] as char);
        }
        if chunk.len() > 2 {
            out.push(TABLE[(n & 63) as usize] as char);
        }
    }
    out
}

fn generate_token() -> String {
    let mut bytes = [0u8; 24];
    if getrandom::fill(&mut bytes).is_err() {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let mixed = format!("{nanos}-{}-{:p}", std::process::id(), &bytes);
        for (i, slot) in bytes.iter_mut().enumerate() {
            slot.clone_from(&(mixed.as_bytes()[i % mixed.len()] ^ (i as u8).wrapping_mul(31)));
        }
    }
    base64_url(&bytes)
}

fn expand_home(raw: &str) -> PathBuf {
    if raw == "~" || raw.starts_with("~/") || raw.starts_with("~\\") {
        let home = env::var("HOME")
            .or_else(|_| env::var("USERPROFILE"))
            .unwrap_or_else(|_| ".".into());
        let rest = raw.trim_start_matches('~').trim_start_matches(['/', '\\']);
        if rest.is_empty() {
            return PathBuf::from(home);
        }
        return PathBuf::from(home).join(rest);
    }
    PathBuf::from(raw)
}

fn normalize_existing_or_parent(path: &Path) -> PathBuf {
    if let Ok(canonical) = std::fs::canonicalize(path) {
        return canonical;
    }
    let absolute = if path.is_absolute() {
        path.to_path_buf()
    } else {
        env::current_dir().unwrap_or_default().join(path)
    };
    let mut base = absolute.clone();
    let mut suffix: Vec<std::ffi::OsString> = Vec::new();
    while let Some(name) = base.file_name().map(|n| n.to_os_string()) {
        suffix.push(name);
        if !base.pop() {
            break;
        }
        if base.exists() {
            break;
        }
    }
    let mut resolved = std::fs::canonicalize(&base).unwrap_or(base);
    for part in suffix.into_iter().rev() {
        // Drop `.` / collapse `..` lexically when parent does not exist yet.
        if part == "." {
            continue;
        }
        if part == ".." {
            resolved.pop();
        } else {
            resolved.push(part);
        }
    }
    resolved
}

fn normalize_lexically(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for component in path.components() {
        match component {
            Component::CurDir => {}
            Component::ParentDir => {
                out.pop();
            }
            other => out.push(other.as_os_str()),
        }
    }
    out
}

impl AccessPolicy {
    pub fn resolve(
        host: &str,
        token: Option<String>,
        read_only: bool,
        allowed_roots: Vec<String>,
    ) -> Self {
        let trimmed = token.unwrap_or_default();
        let mut resolved_token = if trimmed.trim().is_empty() {
            env::var("LOGLAYER_TOKEN").ok().filter(|s| !s.trim().is_empty())
        } else {
            Some(trimmed)
        };
        let resolved_read_only = read_only || truthy_env("LOGLAYER_READ_ONLY");
        let mut raw_roots = allowed_roots;
        if let Ok(env_roots) = env::var("LOGLAYER_ALLOWED_ROOTS") {
            if !env_roots.trim().is_empty() {
                raw_roots.extend(
                    env::split_paths(&env_roots).map(|p| p.to_string_lossy().to_string()),
                );
            }
        }
        let mut roots: Vec<PathBuf> = Vec::new();
        for raw in raw_roots {
            let trimmed = raw.trim();
            if trimmed.is_empty() {
                continue;
            }
            let normalized =
                normalize_lexically(&normalize_existing_or_parent(&expand_home(trimmed)));
            if !roots.contains(&normalized) {
                roots.push(normalized);
            }
        }
        let mut generated_token = false;
        if resolved_token.is_none() && !is_loopback_host(host) {
            resolved_token = Some(generate_token());
            generated_token = true;
        }
        Self {
            token: resolved_token,
            read_only: resolved_read_only,
            allowed_roots: roots,
            generated_token,
        }
    }

    pub fn token_matches(&self, candidate: Option<&str>) -> bool {
        let Some(expected) = self.token.as_deref() else {
            return true;
        };
        let Some(candidate) = candidate else {
            return false;
        };
        let expected = expected.as_bytes();
        let candidate = candidate.as_bytes();
        if expected.len() != candidate.len() {
            return false;
        }
        let mut diff = 0u8;
        for (a, b) in expected.iter().zip(candidate.iter()) {
            diff |= a ^ b;
        }
        diff == 0
    }

    pub fn is_read_only_blocked(&self, method: &str, path: &str) -> bool {
        self.read_only
            && READ_ONLY_BLOCKED
                .iter()
                .any(|(m, p)| *m == method && *p == path)
    }

    pub fn path_allowed(&self, path: &str) -> bool {
        if self.allowed_roots.is_empty() {
            return true;
        }
        if path.trim().is_empty() {
            return false;
        }
        let target = normalize_lexically(&normalize_existing_or_parent(&expand_home(path)));
        self.allowed_roots.iter().any(|root| {
            #[cfg(windows)]
            {
                let target_l = target.to_string_lossy().to_ascii_lowercase();
                let root_l = root.to_string_lossy().to_ascii_lowercase();
                let root_l = root_l.trim_end_matches(['\\', '/']);
                target_l == root_l
                    || target_l
                        .strip_prefix(root_l)
                        .map(|rest| rest.starts_with(['\\', '/']))
                        .unwrap_or(false)
            }
            #[cfg(not(windows))]
            {
                target.starts_with(root)
            }
        })
    }
}

pub fn url_with_token(url: &str, token: Option<&str>) -> String {
    let Some(token) = token else {
        return url.to_string();
    };
    if url.contains('?') {
        format!("{url}&token={token}")
    } else {
        format!("{url}?token={token}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir() -> tempfile::TempDir {
        tempfile::tempdir().unwrap()
    }

    #[test]
    fn token_generation_for_non_loopback_and_constant_time_match() {
        assert!(is_loopback_host("127.0.0.1"));
        assert!(is_loopback_host("localhost"));
        assert!(is_loopback_host("::1"));
        assert!(!is_loopback_host("0.0.0.0"));
        let loopback = AccessPolicy::resolve("127.0.0.1", None, false, vec![]);
        assert!(loopback.token.is_none());
        assert!(loopback.token_matches(None));

        let exposed = AccessPolicy::resolve("0.0.0.0", None, false, vec![]);
        assert!(exposed.generated_token);
        let token = exposed.token.clone().unwrap();
        assert!(token.len() >= 24);
        assert!(exposed.token_matches(Some(&token)));
        assert!(!exposed.token_matches(Some("wrong")));
        assert!(!exposed.token_matches(None));

        let explicit = AccessPolicy::resolve("0.0.0.0", Some("secret".into()), false, vec![]);
        assert!(!explicit.generated_token);
        assert!(explicit.token_matches(Some("secret")));
    }

    #[test]
    fn read_only_blocks_only_explicit_mutations() {
        let policy = AccessPolicy::resolve("127.0.0.1", None, true, vec![]);
        assert!(policy.is_read_only_blocked("POST", "/api/export_logs"));
        assert!(policy.is_read_only_blocked("POST", "/api/cache/clear"));
        assert!(policy.is_read_only_blocked("PUT", "/api/workspace/state"));
        assert!(!policy.is_read_only_blocked("POST", "/api/sync_all"));
        assert!(!policy.is_read_only_blocked("GET", "/api/workspace/state"));
        let normal = AccessPolicy::resolve("127.0.0.1", None, false, vec![]);
        assert!(!normal.is_read_only_blocked("POST", "/api/export_logs"));
    }

    #[test]
    fn allowed_roots_apply_path_validation_with_symlink_resolution() {
        let tmp = temp_dir();
        let root = tmp.path().join("root");
        let outside = tmp.path().join("outside.log");
        std::fs::create_dir(&root).unwrap();
        std::fs::write(&outside, "secret\n").unwrap();
        let inside = root.join("inside.log");
        std::fs::write(&inside, "inside\n").unwrap();
        let new_file = root.join("nested").join("export.txt");

        let policy = AccessPolicy::resolve(
            "127.0.0.1",
            None,
            false,
            vec![root.to_string_lossy().to_string()],
        );
        assert!(policy.path_allowed(&inside.to_string_lossy()));
        assert!(policy.path_allowed(&new_file.to_string_lossy()));
        assert!(!policy.path_allowed(&outside.to_string_lossy()));
        assert!(!policy.path_allowed(&root.join("..").join("outside.log").to_string_lossy()));

        #[cfg(unix)]
        {
            let link = root.join("escape.log");
            std::os::unix::fs::symlink(&outside, &link).unwrap();
            assert!(!policy.path_allowed(&link.to_string_lossy()));
        }
        assert!(!policy.path_allowed(""));
        let unrestricted = AccessPolicy::resolve("127.0.0.1", None, false, vec![]);
        assert!(unrestricted.path_allowed(&outside.to_string_lossy()));
        assert!(unrestricted.path_allowed(""));
    }

    #[test]
    fn url_token_appends_query_safely() {
        assert_eq!(
            url_with_token("http://127.0.0.1:12345", Some("abc")),
            "http://127.0.0.1:12345?token=abc"
        );
        assert_eq!(
            url_with_token("http://127.0.0.1:12345/?x=1", Some("abc")),
            "http://127.0.0.1:12345/?x=1&token=abc"
        );
        assert_eq!(url_with_token("http://x", None), "http://x");
    }
}
