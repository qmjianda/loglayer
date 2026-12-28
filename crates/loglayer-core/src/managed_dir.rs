//! 受管/临时目录安全创建与校验：拒绝符号链接逃逸、收紧私有权限并验证可写。
//!
//! 管理目录（工作区 `.loglayer/*` 与回退临时目录）包含日志派生内容与工作区状态，
//! 创建时必须逐级确认路径不是符号链接、是真实目录且仅当前用户可写，避免
//! 预置符号链接/宽权限目录导致越界写入、内容泄漏或跨用户不可用。

use std::fs::{self, DirBuilder, OpenOptions};
use std::io;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

static PROBE_COUNTER: AtomicU64 = AtomicU64::new(1);
static MANAGED_TMP_COUNTER: AtomicU64 = AtomicU64::new(1);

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

/// 读取受管目录内普通文件的 UTF-8 文本：仅接受真实普通文件，拒绝预置的
/// 符号链接/目录/设备条目，防止经叶节点链接读取工作区或派生目录外部内容。
pub fn read_managed_text(dir: &Path, file_name: &str) -> Option<String> {
    validate_component(file_name).ok()?;
    let path = dir.join(file_name);
    let meta = fs::symlink_metadata(&path).ok()?;
    if meta.file_type().is_symlink() || !meta.file_type().is_file() {
        return None;
    }
    fs::read_to_string(&path).ok()
}

/// 原子写入受管目录内文件：使用唯一临时文件名 + `create_new`（不跟随预置
/// 符号链接/硬链接占位），写入并同步后替换目标；目标若为符号链接仅移除链接
/// 本身（不触碰链接目标），再原子落盘，避免非受信任工作区预置条目越界写。
pub fn write_managed_file_atomic(dir: &Path, file_name: &str, bytes: &[u8]) -> io::Result<()> {
    validate_component(file_name)?;
    let path = dir.join(file_name);
    if let Ok(meta) = fs::symlink_metadata(&path) {
        if meta.file_type().is_symlink() {
            fs::remove_file(&path)?;
        } else if !meta.file_type().is_file() {
            return Err(io::Error::new(
                io::ErrorKind::AlreadyExists,
                format!("managed file path is not a regular file: {}", path.display()),
            ));
        }
    }
    let mut last_exists = None;
    for _ in 0..64 {
        let counter = MANAGED_TMP_COUNTER.fetch_add(1, Ordering::Relaxed);
        let tmp = dir.join(format!(
            ".{file_name}.{}.{counter}.tmp",
            std::process::id()
        ));
        match OpenOptions::new().write(true).create_new(true).open(&tmp) {
            Ok(mut file) => {
                let write_result = file
                    .write_all(bytes)
                    .and_then(|_| file.sync_all());
                drop(file);
                if let Err(error) = write_result {
                    let _ = fs::remove_file(&tmp);
                    return Err(error);
                }
                if let Err(error) = fs::rename(&tmp, &path) {
                    let _ = fs::remove_file(&tmp);
                    return Err(error);
                }
                return Ok(());
            }
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {
                last_exists = Some(error);
            }
            Err(error) => return Err(error),
        }
    }
    Err(last_exists.unwrap_or_else(|| {
        io::Error::new(
            io::ErrorKind::AlreadyExists,
            "could not create a unique managed temp file",
        )
    }))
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

    #[test]
    fn managed_file_helpers_reject_symlink_entries_and_write_safely() {
        let dir = tempfile::tempdir().unwrap();
        let managed = ensure_managed_dir(dir.path(), &["leaf"]).unwrap();
        assert!(write_managed_file_atomic(&managed, "doc.json", b"hello").is_ok());
        assert_eq!(
            read_managed_text(&managed, "doc.json").as_deref(),
            Some("hello")
        );
        assert!(read_managed_text(&managed, "../outside.json").is_none());
        assert!(write_managed_file_atomic(&managed, "../evil.json", b"x").is_err());

        let outside = tempfile::tempdir().unwrap();
        let victim = outside.path().join("victim.txt");
        fs::write(&victim, b"keep").unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::symlink;
            // 目标为符号链接：读取返回 None，写入替换链接本身且不改外部目标。
            fs::remove_file(managed.join("doc.json")).unwrap();
            symlink(&victim, managed.join("doc.json")).unwrap();
            assert!(read_managed_text(&managed, "doc.json").is_none());
            assert!(write_managed_file_atomic(&managed, "doc.json", b"next").is_ok());
            assert_eq!(fs::read(&victim).unwrap(), b"keep");
            assert_eq!(
                read_managed_text(&managed, "doc.json").as_deref(),
                Some("next")
            );
            // 预置任意旧临时文件名符号链接不影响原子写。
            symlink(&victim, managed.join("doc.tmp")).unwrap();
            assert!(write_managed_file_atomic(&managed, "doc.json", b"third").is_ok());
            assert_eq!(fs::read(&victim).unwrap(), b"keep");
            assert_eq!(
                read_managed_text(&managed, "doc.json").as_deref(),
                Some("third")
            );
            // 目录占位不得被当成普通文件读取或覆盖。
            fs::create_dir(managed.join("subdir")).unwrap();
            assert!(read_managed_text(&managed, "subdir").is_none());
            assert!(write_managed_file_atomic(&managed, "subdir", b"x").is_err());
        }
        let _ = victim;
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
