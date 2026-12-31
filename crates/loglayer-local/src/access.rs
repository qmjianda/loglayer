//! 本地访问控制：Bearer 令牌、只读模式与允许根目录白名单。

use std::env;
use std::path::{Component, Path, PathBuf};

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

fn extract_authority_host(authority: &str) -> String {
    let authority = authority.trim();
    if let Some(rest) = authority.strip_prefix('[') {
        return match rest.find(']') {
            Some(end) => rest[..end].to_ascii_lowercase(),
            None => String::new(),
        };
    }
    authority
        .split(':')
        .next()
        .unwrap_or("")
        .trim()
        .trim_end_matches('.')
        .to_ascii_lowercase()
}

/// 浏览器 WebSocket 握手的 Origin 白名单校验：
/// 允许与请求 `Host` 同主机（忽略端口/协议，本地宿主无 TLS）或回环来源；
/// 拒绝 `null`、非 http(s)、带 userinfo 及任意跨源主机。
pub(crate) fn origin_allowed(origin: Option<&str>, host_header: Option<&str>) -> bool {
    let Some(origin) = origin else {
        // 非浏览器客户端不带 Origin，沿用 token 策略即可（浏览器必带 Origin）。
        return true;
    };
    let origin = origin.trim();
    if origin.is_empty() {
        return false;
    }
    let Some((scheme, rest)) = origin.split_once("://") else {
        return false;
    };
    if !scheme.eq_ignore_ascii_case("http") && !scheme.eq_ignore_ascii_case("https") {
        return false;
    }
    let authority = rest.split(['/', '?', '#']).next().unwrap_or("");
    if authority.is_empty() || authority.contains('@') {
        return false;
    }
    let origin_host = extract_authority_host(authority);
    if origin_host.is_empty() {
        return false;
    }
    let request_host = host_header.map(extract_authority_host).unwrap_or_default();
    if !request_host.is_empty() && origin_host.eq_ignore_ascii_case(&request_host) {
        return true;
    }
    if is_loopback_host(&origin_host)
        && (request_host.is_empty() || is_loopback_host(&request_host))
    {
        return true;
    }
    false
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

pub(crate) fn expand_tilde(raw: &str) -> PathBuf {
    let home = env::var("HOME")
        .or_else(|_| env::var("USERPROFILE"))
        .unwrap_or_else(|_| ".".into());
    expand_tilde_with_home(raw, &home)
}

pub(crate) fn expand_tilde_with_home(raw: &str, home: &str) -> PathBuf {
    if raw == "~" || raw.starts_with("~/") || raw.starts_with("~\\") {
        let rest = raw.trim_start_matches('~').trim_start_matches(['/', '\\']);
        if rest.is_empty() {
            PathBuf::from(home)
        } else {
            PathBuf::from(home).join(rest)
        }
    } else {
        PathBuf::from(raw)
    }
}

enum PathPart {
    Prefix(std::ffi::OsString),
    Root,
    Parent,
    Normal(std::ffi::OsString),
}

fn owned_components(path: &Path) -> std::collections::VecDeque<PathPart> {
    path.components()
        .filter_map(|component| match component {
            Component::Prefix(prefix) => Some(PathPart::Prefix(prefix.as_os_str().to_os_string())),
            Component::RootDir => Some(PathPart::Root),
            Component::CurDir => None,
            Component::ParentDir => Some(PathPart::Parent),
            Component::Normal(name) => Some(PathPart::Normal(name.to_os_string())),
        })
        .collect()
}

/// 对已存在的最长前缀做 `canonicalize`，缺失后缀按字面拼回；
/// 保留平台真实路径语义（Windows verbatim/UNC 前缀与大小写）。
fn canonicalize_existing_prefix(path: &Path) -> PathBuf {
    if let Ok(canonical) = std::fs::canonicalize(path) {
        return canonical;
    }
    let mut base = path.to_path_buf();
    let mut suffix: Vec<std::ffi::OsString> = Vec::new();
    while let Some(name) = base.file_name().map(|n| n.to_os_string()) {
        suffix.push(name);
        if !base.pop() {
            break;
        }
        if let Ok(canonical) = std::fs::canonicalize(&base) {
            let mut resolved = canonical;
            for part in suffix.into_iter().rev() {
                resolved.push(part);
            }
            return resolved;
        }
    }
    path.to_path_buf()
}

/// 物理展开路径中的符号链接分量（含指向尚未创建目标的悬空链接与最终分量链接），
/// 再规范化已存在前缀。链接环（超过上限）返回 `None`，调用方必须按越界拒绝。
fn resolve_access_path(path: &Path) -> Option<PathBuf> {
    const MAX_SYMLINK_HOPS: usize = 40;
    let absolute = if path.is_absolute() {
        path.to_path_buf()
    } else {
        env::current_dir().ok()?.join(path)
    };
    let mut resolved = PathBuf::new();
    let mut pending = owned_components(&absolute);
    let mut hops = 0usize;
    while let Some(part) = pending.pop_front() {
        match part {
            PathPart::Parent => {
                resolved.pop();
            }
            PathPart::Prefix(value) => resolved.push(value),
            PathPart::Root => resolved.push(std::path::MAIN_SEPARATOR_STR),
            PathPart::Normal(name) => {
                resolved.push(&name);
                let is_symlink = std::fs::symlink_metadata(&resolved)
                    .map(|meta| meta.file_type().is_symlink())
                    .unwrap_or(false);
                if is_symlink {
                    hops += 1;
                    if hops > MAX_SYMLINK_HOPS {
                        return None;
                    }
                    let target = std::fs::read_link(&resolved).ok()?;
                    resolved.pop();
                    if target.has_root() {
                        if target.is_absolute() {
                            resolved.clear();
                        } else {
                            // Windows 根相对链接（\foo）：保留当前盘符或 UNC 前缀后重新从根解析。
                            let prefix = match resolved.components().next() {
                                Some(Component::Prefix(prefix)) => {
                                    Some(prefix.as_os_str().to_os_string())
                                }
                                _ => None,
                            };
                            resolved = prefix.map(PathBuf::from).unwrap_or_default();
                        }
                    }
                    let mut target_parts = owned_components(&target);
                    target_parts.extend(pending);
                    pending = target_parts;
                }
            }
        }
    }
    Some(canonicalize_existing_prefix(&resolved))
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

/// 判断两个路径是否指向同一个已存在文件：解析符号链接/相对段后比较，
/// 并在 Unix 上用 (dev, ino) 覆盖硬链接别名，避免写出路径误覆盖当前打开的源文件。
pub(crate) fn paths_refer_to_same_file(left: &Path, right: &Path) -> bool {
    if let (Ok(left_canon), Ok(right_canon)) =
        (std::fs::canonicalize(left), std::fs::canonicalize(right))
    {
        #[cfg(windows)]
        {
            if left_canon
                .to_string_lossy()
                .eq_ignore_ascii_case(&right_canon.to_string_lossy())
            {
                return true;
            }
        }
        #[cfg(not(windows))]
        {
            if left_canon == right_canon {
                return true;
            }
        }
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        if let (Ok(left_meta), Ok(right_meta)) =
            (std::fs::metadata(left), std::fs::metadata(right))
        {
            if left_meta.dev() == right_meta.dev() && left_meta.ino() == right_meta.ino() {
                return true;
            }
        }
    }
    false
}

/// 解析访问令牌：显式 CLI 令牌（即使空白/空串）优先于 `LOGLAYER_TOKEN`，
/// 与旧 Python `token if token is not None else env.get(...)` 语义一致；
/// 结果去除前后空白，空串视为未配置（回环无鉴权，非回环自动生成）。
fn resolve_token(cli_token: Option<String>, env_token: Option<String>) -> Option<String> {
    cli_token
        .or(env_token)
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty())
}

impl AccessPolicy {
    pub fn resolve(
        host: &str,
        token: Option<String>,
        read_only: bool,
        allowed_roots: Vec<String>,
    ) -> Self {
        let mut resolved_token = resolve_token(token, env::var("LOGLAYER_TOKEN").ok());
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
            let expanded = expand_tilde(trimmed);
            let normalized = resolve_access_path(&expanded)
                .unwrap_or_else(|| normalize_lexically(&expanded));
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

    pub fn path_allowed(&self, path: &str) -> bool {
        if self.allowed_roots.is_empty() {
            return true;
        }
        if path.trim().is_empty() {
            return false;
        }
        let expanded = expand_tilde(path);
        let Some(target) = resolve_access_path(&expanded) else {
            return false;
        };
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

fn encode_query_component(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    for byte in raw.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.' | b'~') {
            out.push(byte as char);
        } else {
            out.push_str(&format!("%{byte:02X}"));
        }
    }
    out
}

pub fn url_with_token(url: &str, token: Option<&str>) -> String {
    let Some(token) = token else {
        return url.to_string();
    };
    let encoded = encode_query_component(token);
    // token 属于查询参数，必须插在 fragment（#...）之前，否则浏览器不会随请求发送。
    let (base, fragment) = match url.split_once('#') {
        Some((base, fragment)) => (base, Some(fragment)),
        None => (url, None),
    };
    let separator = if base.contains('?') { '&' } else { '?' };
    let mut out = format!("{base}{separator}token={encoded}");
    if let Some(fragment) = fragment {
        out.push('#');
        out.push_str(fragment);
    }
    out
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
    fn token_resolution_trims_whitespace_for_cli_and_env() {
        let explicit = AccessPolicy::resolve(
            "127.0.0.1",
            Some("  secret-token  ".into()),
            false,
            vec![],
        );
        assert_eq!(
            explicit.token.as_deref(),
            Some("secret-token"),
            "令牌前后空白必须裁剪（旧 Python AccessPolicy.resolve strip 语义）"
        );
        assert!(explicit.token_matches(Some("secret-token")));
        assert!(!explicit.token_matches(Some("  secret-token  ")));
    }

    #[test]
    fn token_resolution_prefers_explicit_cli_even_when_blank() {
        assert_eq!(
            resolve_token(Some("  cli-token ".into()), Some("env-token".into())),
            Some("cli-token".into()),
            "显式 CLI 令牌优先并裁剪空白"
        );
        assert_eq!(
            resolve_token(None, Some("  env-token  ".into())),
            Some("env-token".into()),
            "未提供 CLI 令牌时读取环境变量并裁剪空白"
        );
        assert_eq!(
            resolve_token(Some("   ".into()), Some("env-token".into())),
            None,
            "显式空白 CLI 令牌覆盖环境变量，不得回退 env"
        );
        assert_eq!(resolve_token(Some(String::new()), Some("env-token".into())), None);
        assert_eq!(resolve_token(None, Some("   ".into())), None);
        assert_eq!(resolve_token(None, None), None);
    }

    #[test]
    fn read_only_policy_resolves_from_argument_or_env() {
        let policy = AccessPolicy::resolve("127.0.0.1", None, true, vec![]);
        assert!(policy.read_only);
        let normal = AccessPolicy::resolve("127.0.0.1", None, false, vec![]);
        assert!(!normal.read_only);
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
    fn allowed_roots_reject_dangling_symlink_escapes() {
        let tmp = temp_dir();
        let root = tmp.path().join("root");
        let outside = tmp.path().join("outside");
        std::fs::create_dir(&root).unwrap();
        std::fs::create_dir(&outside).unwrap();
        let policy = AccessPolicy::resolve(
            "127.0.0.1",
            None,
            false,
            vec![root.to_string_lossy().to_string()],
        );

        #[cfg(unix)]
        {
            use std::os::unix::fs::symlink;
            // 最终分量是悬空符号链接且指向白名单外：目标尚不存在也必须拒绝。
            let escape_file = root.join("escape.log");
            symlink(outside.join("secret.log"), &escape_file).unwrap();
            assert!(
                !policy.path_allowed(&escape_file.to_string_lossy()),
                "悬空符号链接指向白名单外必须拒绝"
            );

            // 悬空目录符号链接同样不得借后续路径逃逸。
            let escape_dir = root.join("escape-dir");
            symlink(outside.join("newdir"), &escape_dir).unwrap();
            assert!(
                !policy.path_allowed(&escape_dir.join("out.log").to_string_lossy()),
                "悬空目录符号链接逃逸必须拒绝"
            );

            // 指向白名单内的悬空符号链接仍应允许。
            let inside_link = root.join("inside-link.log");
            symlink(root.join("created.log"), &inside_link).unwrap();
            assert!(
                policy.path_allowed(&inside_link.to_string_lossy()),
                "指向白名单内目标的悬空符号链接应允许"
            );

            // 符号链接环不得被当作白名单内路径放行。
            let loop_a = root.join("loop-a");
            let loop_b = root.join("loop-b");
            symlink(&loop_b, &loop_a).unwrap();
            symlink(&loop_a, &loop_b).unwrap();
            assert!(
                !policy.path_allowed(&loop_a.to_string_lossy()),
                "符号链接环必须拒绝"
            );
        }
        let _ = &outside;
    }

    #[test]
    fn tilde_expansion_handles_root_and_both_separators() {
        let home = Path::new("/home/tester");
        assert_eq!(expand_tilde_with_home("~", "/home/tester"), home);
        assert_eq!(
            expand_tilde_with_home("~/logs/app.log", "/home/tester"),
            home.join("logs/app.log")
        );
        assert_eq!(
            expand_tilde_with_home("~\\logs\\app.log", "/home/tester"),
            home.join("logs\\app.log")
        );
        assert_eq!(
            expand_tilde_with_home("/var/log/app.log", "/home/tester"),
            PathBuf::from("/var/log/app.log")
        );
        assert_eq!(
            expand_tilde_with_home("~other/app.log", "/home/tester"),
            PathBuf::from("~other/app.log")
        );
    }

    #[test]
    fn paths_refer_to_same_file_detects_aliases_and_hardlinks() {
        let tmp = temp_dir();
        let original = tmp.path().join("source.log");
        let other = tmp.path().join("other.log");
        std::fs::write(&original, "log\n").unwrap();
        std::fs::write(&other, "other\n").unwrap();
        assert!(paths_refer_to_same_file(&original, &original));
        assert!(paths_refer_to_same_file(
            &original,
            &tmp.path().join(".").join("source.log")
        ));
        assert!(!paths_refer_to_same_file(&original, &other));
        assert!(!paths_refer_to_same_file(
            &original,
            &tmp.path().join("missing.log")
        ));
        #[cfg(unix)]
        {
            let symlink = tmp.path().join("symlink.log");
            std::os::unix::fs::symlink(&original, &symlink).unwrap();
            assert!(paths_refer_to_same_file(&original, &symlink));
            let hardlink = tmp.path().join("hardlink.log");
            std::fs::hard_link(&original, &hardlink).unwrap();
            assert!(paths_refer_to_same_file(&original, &hardlink));
        }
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

    #[test]
    fn url_token_percent_encodes_reserved_characters() {
        let token = "a b&c=d#e+f/g?h%i中";
        assert_eq!(
            url_with_token("http://127.0.0.1:12345", Some(token)),
            "http://127.0.0.1:12345?token=a%20b%26c%3Dd%23e%2Bf%2Fg%3Fh%25i%E4%B8%AD"
        );
        assert_eq!(
            url_with_token("http://127.0.0.1:12345/?x=1", Some("x&y")),
            "http://127.0.0.1:12345/?x=1&token=x%26y"
        );
    }

    #[test]
    fn url_token_is_inserted_before_fragment() {
        assert_eq!(
            url_with_token("http://localhost:3000/?foo=1#frag", Some("abc")),
            "http://localhost:3000/?foo=1&token=abc#frag",
            "已有查询参数与 fragment 时 token 必须位于 # 之前"
        );
        assert_eq!(
            url_with_token("http://localhost:3000/#frag", Some("abc")),
            "http://localhost:3000/?token=abc#frag"
        );
    }
    #[test]
    fn origin_allowlist_blocks_cross_site_and_allows_same_origin_or_loopback() {
        assert!(origin_allowed(
            Some("http://127.0.0.1:12345"),
            Some("127.0.0.1:12345")
        ));
        assert!(origin_allowed(
            Some("http://localhost:3000"),
            Some("127.0.0.1:12345")
        ));
        assert!(origin_allowed(
            Some("https://localhost:8443"),
            Some("127.0.0.1:12345")
        ));
        assert!(origin_allowed(
            Some("http://[::1]:3000"),
            Some("[::1]:12345")
        ));
        assert!(origin_allowed(
            Some("http://logs.internal:12345"),
            Some("logs.internal:12345")
        ));
        assert!(!origin_allowed(
            Some("http://localhost:3000"),
            Some("logs.internal:12345")
        ));
        assert!(!origin_allowed(
            Some("https://evil.example"),
            Some("127.0.0.1:12345")
        ));
        assert!(!origin_allowed(
            Some("http://127.0.0.1.evil.example"),
            Some("127.0.0.1:12345")
        ));
        assert!(!origin_allowed(
            Some("http://evil.example:12345"),
            Some("127.0.0.1:12345")
        ));
        assert!(!origin_allowed(Some("null"), Some("127.0.0.1:12345")));
        assert!(!origin_allowed(
            Some("file:///tmp"),
            Some("127.0.0.1:12345")
        ));
        assert!(!origin_allowed(
            Some("http://user@localhost:3000"),
            Some("127.0.0.1:12345")
        ));
        assert!(origin_allowed(None, Some("127.0.0.1:12345")));
    }
}
