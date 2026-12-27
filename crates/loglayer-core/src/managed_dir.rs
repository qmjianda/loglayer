//! 受管/临时目录安全创建与校验：拒绝符号链接逃逸、收紧私有权限并验证可写。
//!
//! 管理目录（工作区 `.loglayer/*` 与回退临时目录）包含日志派生内容与工作区状态，
//! 创建时必须逐级确认路径不是符号链接、是真实目录且仅当前用户可写，避免
//! 预置符号链接/宽权限目录导致越界写入、内容泄漏或跨用户不可用。

use std::fs::{self, DirBuilder, OpenOptions};
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

static PROBE_COUNTER: AtomicU64 = AtomicU64::new(1);

/// 将任意用户标识（UID/USER/USERNAME 环境变量）净化为安全的单级目录名片段。
pub fn sanitize_scope_component(raw: &str) -> String {
    let sanitized: String = raw
        .trim()
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.') {
                c
            } else {
                '_'
            }
        })
        .take(32)
        .collect();
    if sanitized.is_empty() || sanitized == "." || sanitized == ".." {
        "user".to_string()
    } else {
        sanitized
    }
}

/// 当前进程用户的隔离目录片段（Unix 优先 UID，Windows 回退 USERNAME）。
pub fn user_scope_component() -> String {
    let raw = std::env::var("UID")
        .ok()
        .filter(|value| !value.trim().is_empty())
        .or_else(|| std::env::var("USER").ok())
        .or_else(|| std::env::var("USERNAME").ok())
        .unwrap_or_default();
    sanitize_scope_component(&raw)
}

fn validate_component(part: &str) -> io::Result<()> {
    if part.is_empty()
        || part == "."
        || part == ".."
        || part.contains('/')
        || part.contains('\\')
        || part.contains('\0')
    {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "invalid managed directory component",
        ));
    }
    Ok(())
}

fn create_private_dir(path: &Path) -> io::Result<()> {
    let mut builder = DirBuilder::new();
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt;
        builder.mode(0o700);
    }
    builder.create(path)
}

#[cfg(unix)]
fn enforce_private_dir(path: &Path) -> io::Result<()> {
    use std::os::unix::fs::PermissionsExt;
    let meta = fs::symlink_metadata(path)?;
    if meta.file_type().is_symlink() || !meta.is_dir() {
        return Err(io::Error::new(
            io::ErrorKind::PermissionDenied,
            format!("managed path is not a real directory: {}", path.display()),
        ));
    }
    if meta.permissions().mode() & 0o077 != 0 {
        fs::set_permissions(path, fs::Permissions::from_mode(0o700))?;
    }
    let verified = fs::symlink_metadata(path)?;
    if verified.file_type().is_symlink()
        || !verified.is_dir()
        || verified.permissions().mode() & 0o077 != 0
    {
        return Err(io::Error::new(
            io::ErrorKind::PermissionDenied,
            format!("managed directory is not private: {}", path.display()),
        ));
    }
    Ok(())
}

#[cfg(not(unix))]
fn enforce_private_dir(path: &Path) -> io::Result<()> {
    let meta = fs::symlink_metadata(path)?;
    if meta.file_type().is_symlink() || !meta.is_dir() {
        return Err(io::Error::new(
            io::ErrorKind::PermissionDenied,
            format!("managed path is not a real directory: {}", path.display()),
        ));
    }
    Ok(())
}

fn probe_writable_dir(dir: &Path) -> io::Result<()> {
    let counter = PROBE_COUNTER.fetch_add(1, Ordering::Relaxed);
    let probe = dir.join(format!(".probe-{}-{counter}", std::process::id()));
    let file = OpenOptions::new().write(true).create_new(true).open(&probe)?;
    drop(file);
    let _ = fs::remove_file(&probe);
    Ok(())
}

/// 逐级校验/创建 `base` 下的受管子目录：
/// - `create=true` 时逐级 `create_dir`（不跟随符号链接），新建目录在 Unix 上为 `0700`；
/// - `private=true` 时拒绝符号链接/非目录，并收紧为仅当前用户可访问（Unix；
///   旧版本遗留的同属主目录会被安全收紧）；
/// - `require_writable=true` 时在目录内创建并删除探测文件，确认真正可写（同时排除
///   被其他用户占有但 chmod 成功的异常目录）。
pub fn ensure_safe_subdir(
    base: &Path,
    parts: &[&str],
    create: bool,
    private: bool,
    require_writable: bool,
) -> io::Result<PathBuf> {
    let mut current = base.to_path_buf();
    for part in parts {
        validate_component(part)?;
        current.push(part);
        let mut retried = false;
        loop {
            match fs::symlink_metadata(&current) {
                Ok(meta) => {
                    if meta.file_type().is_symlink() {
                        return Err(io::Error::new(
                            io::ErrorKind::PermissionDenied,
                            format!(
                                "managed directory must not be a symbolic link: {}",
                                current.display()
                            ),
                        ));
                    }
                    if !meta.is_dir() {
                        return Err(io::Error::new(
                            io::ErrorKind::AlreadyExists,
                            format!("managed path is not a directory: {}", current.display()),
                        ));
                    }
                    if private {
                        enforce_private_dir(&current)?;
                    }
                    if require_writable {
                        probe_writable_dir(&current)?;
                    }
                    break;
                }
                Err(error) if error.kind() == io::ErrorKind::NotFound => {
                    if !create {
                        return Err(error);
                    }
                    match create_private_dir(&current) {
                        Ok(()) => {}
                        Err(error)
                            if error.kind() == io::ErrorKind::AlreadyExists && !retried =>
                        {
                            // 创建前被其他进程/攻击者抢先放置：重新走完整校验分支。
                            retried = true;
                            continue;
                        }
                        Err(error) => return Err(error),
                    }
                }
                Err(error) => return Err(error),
            }
        }
    }
    Ok(current)
}

/// 创建并校验受管目录（私有、不可为符号链接、已验证可写）。
pub fn ensure_managed_dir(base: &Path, parts: &[&str]) -> io::Result<PathBuf> {
    ensure_safe_subdir(base, parts, true, true, true)
}

/// 校验已存在受管目录（不创建、不写探测文件；可选收紧私有权限）。
pub fn validate_managed_dir(
    base: &Path,
    parts: &[&str],
    private: bool,
    require_writable: bool,
) -> io::Result<PathBuf> {
    ensure_safe_subdir(base, parts, false, private, require_writable)
}

/// 系统临时目录下的按用户隔离回退目录：`<temp_root>/loglayer-<scope>/<leaf>`。
pub fn managed_temp_subdir(temp_root: &Path, leaf: &str) -> io::Result<PathBuf> {
    let scope = format!("loglayer-{}", user_scope_component());
    ensure_managed_dir(temp_root, &[&scope, leaf])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scope_component_is_single_safe_segment() {
        assert_eq!(sanitize_scope_component("hqm"), "hqm");
        assert_eq!(sanitize_scope_component("../../evil"), ".._.._evil");
        assert_eq!(sanitize_scope_component("a/b\\c"), "a_b_c");
        assert_eq!(sanitize_scope_component(".."), "user");
        assert_eq!(sanitize_scope_component(""), "user");
        assert!(sanitize_scope_component(&"x".repeat(100)).len() <= 32);
    }

    #[test]
    fn rejects_non_directory_path_without_following() {
        let base = tempfile::tempdir().unwrap();
        std::fs::write(base.path().join("blocked"), b"x").unwrap();
        let error = ensure_managed_dir(base.path(), &["blocked", "child"]).unwrap_err();
        assert!(
            matches!(
                error.kind(),
                io::ErrorKind::AlreadyExists | io::ErrorKind::NotADirectory
            ),
            "unexpected error: {error:?}"
        );
        assert!(ensure_managed_dir(base.path(), &["..", "escape"]).is_err());
        assert!(ensure_managed_dir(base.path(), &["bad/name"]).is_err());
    }

    #[cfg(unix)]
    #[test]
    fn rejects_symlink_without_writing_target() {
        use std::os::unix::fs::symlink;
        let base = tempfile::tempdir().unwrap();
        let outside = tempfile::tempdir().unwrap();
        symlink(outside.path(), base.path().join("link")).unwrap();
        let error = ensure_managed_dir(base.path(), &["link", "child"]).unwrap_err();
        assert_eq!(error.kind(), io::ErrorKind::PermissionDenied);
        assert_eq!(std::fs::read_dir(outside.path()).unwrap().count(), 0);
        // 只读校验同样拒绝符号链接。
        assert!(validate_managed_dir(base.path(), &["link", "child"], true, false).is_err());
    }

    #[cfg(unix)]
    #[test]
    fn creates_private_chain_and_tightens_legacy_directory() {
        use std::os::unix::fs::PermissionsExt;
        let base = tempfile::tempdir().unwrap();
        let created = ensure_managed_dir(base.path(), &["scope", "leaf"]).unwrap();
        for dir in [base.path().join("scope"), created.clone()] {
            let mode = std::fs::symlink_metadata(&dir)
                .unwrap()
                .permissions()
                .mode();
            assert_eq!(mode & 0o077, 0, "managed dir must be private: {:o}", mode);
        }

        // 旧版本遗留的 0755 同属主目录应被安全收紧并可继续使用。
        let legacy = tempfile::tempdir().unwrap();
        let scope = legacy.path().join("scope");
        std::fs::create_dir_all(scope.join("leaf")).unwrap();
        std::fs::set_permissions(&scope, std::fs::Permissions::from_mode(0o755)).unwrap();
        let dir = ensure_managed_dir(legacy.path(), &["scope", "leaf"]).unwrap();
        assert_eq!(
            std::fs::symlink_metadata(&scope).unwrap().permissions().mode() & 0o077,
            0
        );
        assert!(dir.ends_with("scope/leaf"));
    }
}
