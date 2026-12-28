//! gzip 日志解压到受管工作区缓存（源文件不修改；失败清理临时文件）。

use crate::source::{file_content_fingerprint, CoreError};
use flate2::read::MultiGzDecoder;
use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

pub fn is_gzip_path(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .map(|e| e.eq_ignore_ascii_case("gz"))
        .unwrap_or(false)
}

fn fnv1a_hex(data: &[u8]) -> String {
    let mut hash: u64 = 0xcbf29ce484222325;
    for b in data {
        hash ^= *b as u64;
        hash = hash.wrapping_mul(0x100000001b3);
    }
    format!("{hash:016x}")
}

fn source_ids(source_path: &Path) -> (String, String) {
    let canonical = fs::canonicalize(source_path).unwrap_or_else(|_| source_path.to_path_buf());
    let source_id = fnv1a_hex(canonical.to_string_lossy().as_bytes());
    let mut snapshot = String::from("0");
    if let Ok(meta) = fs::metadata(source_path) {
        let mtime = meta
            .modified()
            .ok()
            .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        // 源快照键必须覆盖内容与文件身份，不能只看 mtime+len：
        // 同大小同 mtime 改写/保留时间戳的同步仍须生成新缓存（与 watch 快照同一族防线）。
        let identity = file_identity_key(&meta);
        let content = file_content_fingerprint(source_path).unwrap_or_default();
        let key = format!("{mtime}-{}-{identity}-{content}", meta.len());
        // 仅取可读短哈希作为文件名片段
        let hash = fnv1a_hex(key.as_bytes());
        snapshot = hash[..12].to_string();
    }
    (source_id, snapshot)
}

fn file_identity_key(meta: &fs::Metadata) -> String {
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        return format!(
            "{}-{}-{}",
            meta.dev(),
            meta.ino(),
            meta.ctime() as i128 * 1_000_000_000 + meta.ctime_nsec() as i128
        );
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        return format!("{}", meta.creation_time());
    }
    #[cfg(not(any(unix, windows)))]
    {
        let _ = meta;
        "0".to_string()
    }
}

fn copy_gzip_decoded<R: Read, W: Write>(decoder: &mut R, out: &mut W) -> Result<(), CoreError> {
    let mut buf = [0u8; 16 * 1024];
    loop {
        let n = match decoder.read(&mut buf) {
            Ok(0) => break,
            Ok(n) => n,
            // 仅解码/解压读取失败属于损坏 gzip；输出写入失败保留 Io 以触发临时目录回退。
            Err(error) => return Err(CoreError::InvalidData(format!("invalid gzip: {error}"))),
        };
        out.write_all(&buf[..n])?;
    }
    out.flush()?;
    Ok(())
}

fn decompress_to(source: &Path, target: &Path) -> Result<(), CoreError> {
    let parent = target.parent().ok_or_else(|| CoreError::InvalidData("invalid gzip target".into()))?;
    // parent 目录由 materialize_gzip 经 managed_dir 共享防线校验/创建，此处不再盲目 create_dir_all
    // （避免在竞态下重新跟随符号链接创建目录）。
    let tmp = tempfile::Builder::new()
        .prefix(".tmp-")
        .suffix(".log")
        .tempfile_in(parent)?;
    let raw = File::open(source)?;
    let mut decoder = MultiGzDecoder::new(raw);
    {
        let mut out = tmp.as_file();
        copy_gzip_decoded(&mut decoder, &mut out)?;
    }
    tmp.persist(target).map_err(|e| CoreError::Io(e.error))?;
    Ok(())
}

fn cleanup_stale(cache_dir: &Path, source_id: &str, keep: &Path) {
    if let Ok(entries) = fs::read_dir(cache_dir) {
        for entry in entries.flatten() {
            let name = entry.file_name();
            let name = name.to_string_lossy();
            if name.starts_with(&format!("{source_id}-")) && entry.path() != keep {
                let _ = fs::remove_file(entry.path());
            }
        }
    }
}

fn prepare_in_dir(source: &Path, cache_dir: &Path, source_id: &str, snapshot: &str) -> Result<PathBuf, CoreError> {
    let target = cache_dir.join(format!("{source_id}-{snapshot}.log"));
    // 仅复用真实普通文件缓存条目；预置符号链接/目录等占位只移除链接/文件本身
    // （绝不跟随目标）后重新解压，防止读取派生目录外的任意文件。
    let existing_is_regular = matches!(
        fs::symlink_metadata(&target),
        Ok(meta) if meta.file_type().is_file()
    );
    if !existing_is_regular {
        if fs::symlink_metadata(&target).is_ok() {
            fs::remove_file(&target).map_err(CoreError::Io)?;
        }
        if let Err(err) = decompress_to(source, &target) {
            let _ = fs::remove_file(&target);
            return Err(err);
        }
    }
    cleanup_stale(cache_dir, source_id, &target);
    Ok(target)
}

/// 解压到 `.loglayer/decompressed/<id>-<snapshot>.log`，失败时尽量清理空目录。
pub fn materialize_gzip(source_path: &Path, workspace_dir: Option<&Path>) -> Result<PathBuf, CoreError> {
    materialize_gzip_with_temp(source_path, workspace_dir, &std::env::temp_dir())
}

fn materialize_gzip_with_temp(
    source_path: &Path,
    workspace_dir: Option<&Path>,
    temp_root: &Path,
) -> Result<PathBuf, CoreError> {
    let (source_id, snapshot) = source_ids(source_path);
    if let Some(workspace) = workspace_dir {
        let loglayer_dir = workspace.join(".loglayer");
        let primary_guess = loglayer_dir.join("decompressed");
        let loglayer_existed = fs::symlink_metadata(&loglayer_dir).is_ok();
        let dir_existed = fs::symlink_metadata(&primary_guess).is_ok();
        match crate::managed_dir::ensure_managed_dir(workspace, &[".loglayer", "decompressed"]) {
            Ok(primary_dir) => {
                match prepare_in_dir(source_path, &primary_dir, &source_id, &snapshot) {
                    Ok(path) => return Ok(path),
                    Err(err) => {
                        if !dir_existed {
                            let _ = fs::remove_dir(&primary_dir);
                            if !loglayer_existed {
                                let _ = fs::remove_dir(&loglayer_dir);
                            }
                        }
                        // 仅 I/O 不可写时回退系统临时目录；损坏 gzip 直接报错。
                        if !matches!(err, CoreError::Io(_)) {
                            return Err(err);
                        }
                    }
                }
            }
            Err(_) => {
                // 工作区 `.loglayer` / `decompressed` 为符号链接或普通文件时不得跟随写入，
                // 视为工作区缓存不可用并回退按用户隔离的安全临时目录。
            }
        }
    }
    let fallback = crate::managed_dir::managed_temp_subdir(temp_root, "decompressed")
        .map_err(CoreError::Io)?;
    prepare_in_dir(source_path, &fallback, &source_id, &snapshot)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io;
    use flate2::write::GzEncoder;
    use flate2::Compression;

    #[test]
    fn decompresses_and_cleans_up_on_failure() {
        let tmp = tempfile::tempdir().unwrap();
        let gz_path = tmp.path().join("a.log.gz");
        let bytes = b"line1\nline2\n";
        let mut enc = GzEncoder::new(Vec::new(), Compression::default());
        enc.write_all(bytes).unwrap();
        let compressed = enc.finish().unwrap();
        fs::write(&gz_path, &compressed).unwrap();
        let target = materialize_gzip(&gz_path, Some(tmp.path())).unwrap();
        assert_eq!(fs::read(target).unwrap(), bytes);

        let bad = tmp.path().join("bad.log.gz");
        fs::write(&bad, b"not-gzip").unwrap();
        assert!(materialize_gzip(&bad, Some(tmp.path())).is_err());
    }

    struct FailingWriter;

    impl Write for FailingWriter {
        fn write(&mut self, _buf: &[u8]) -> io::Result<usize> {
            Err(io::Error::other("disk full"))
        }

        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    #[test]
    fn gzip_write_errors_are_io_for_temp_fallback_while_corrupt_data_is_invalid() {
        let mut compressed = Vec::new();
        {
            let mut encoder = GzEncoder::new(&mut compressed, Compression::default());
            encoder.write_all(b"line1\n").unwrap();
            encoder.finish().unwrap();
        }
        let mut decoder = MultiGzDecoder::new(compressed.as_slice());
        let mut writer = FailingWriter;
        let err = copy_gzip_decoded(&mut decoder, &mut writer).unwrap_err();
        assert!(
            matches!(err, CoreError::Io(_)),
            "输出写入失败必须映射为 Io 以触发临时目录回退，而不是 invalid gzip: {err:?}"
        );

        let mut bad = MultiGzDecoder::new(b"not gzip".as_slice());
        let mut sink = Vec::new();
        let err = copy_gzip_decoded(&mut bad, &mut sink).unwrap_err();
        assert!(
            matches!(err, CoreError::InvalidData(_)),
            "损坏 gzip 读取失败必须保持 InvalidData: {err:?}"
        );
    }

    #[test]
    fn same_size_same_mtime_content_change_rebuilds_gzip_cache() {
        let tmp = tempfile::tempdir().unwrap();
        let gz_path = tmp.path().join("app.log.gz");
        let encode = |content: &[u8]| {
            let mut encoder = GzEncoder::new(Vec::new(), Compression::none());
            encoder.write_all(content).unwrap();
            encoder.finish().unwrap()
        };
        let first = encode(b"first line\n");
        fs::write(&gz_path, &first).unwrap();
        let original_mtime = fs::metadata(&gz_path).unwrap().modified().unwrap();
        let first_target = materialize_gzip(&gz_path, Some(tmp.path())).unwrap();
        assert_eq!(fs::read(&first_target).unwrap(), b"first line\n");

        // 同长度内容 + 恢复原 mtime（同步/解包/低精度文件系统常见）必须使缓存失效。
        let second = encode(b"other line\n");
        assert_eq!(first.len(), second.len());
        fs::write(&gz_path, &second).unwrap();
        std::fs::File::options()
            .write(true)
            .open(&gz_path)
            .unwrap()
            .set_modified(original_mtime)
            .unwrap();
        let second_target = materialize_gzip(&gz_path, Some(tmp.path())).unwrap();
        assert_eq!(
            fs::read(&second_target).unwrap(),
            b"other line\n",
            "source content change with restored mtime must not reuse stale decompressed cache"
        );
        assert_ne!(first_target, second_target);
    }

    fn gzip_bytes(content: &[u8]) -> Vec<u8> {
        let mut enc = GzEncoder::new(Vec::new(), Compression::default());
        enc.write_all(content).unwrap();
        enc.finish().unwrap()
    }

    #[cfg(unix)]
    #[test]
    fn fallback_decompressed_dir_rejects_symlinked_temp_scope() {
        let temp_base = tempfile::tempdir().unwrap();
        let outside = tempfile::tempdir().unwrap();
        let workspace = tempfile::tempdir().unwrap();
        let gz_path = workspace.path().join("app.log.gz");
        fs::write(&gz_path, gzip_bytes(b"line1\n")).unwrap();
        // 工作区 .loglayer 被普通文件占用，强制走回退目录。
        fs::write(workspace.path().join(".loglayer"), b"blocked").unwrap();
        let scope = format!(
            "loglayer-{}",
            crate::managed_dir::user_scope_component()
        );
        std::os::unix::fs::symlink(outside.path(), temp_base.path().join(scope)).unwrap();

        let result = materialize_gzip_with_temp(&gz_path, Some(workspace.path()), temp_base.path());
        assert!(
            result.is_err(),
            "符号链接回退目录必须拒绝，不得写入外部目录: {result:?}"
        );
        assert_eq!(
            fs::read_dir(outside.path()).unwrap().count(),
            0,
            "不得在符号链接目标内写入解压缓存"
        );
    }

    #[cfg(unix)]
    #[test]
    fn workspace_loglayer_symlink_does_not_escape_but_uses_safe_fallback() {
        let temp_base = tempfile::tempdir().unwrap();
        let outside = tempfile::tempdir().unwrap();
        let workspace = tempfile::tempdir().unwrap();
        let gz_path = workspace.path().join("app.log.gz");
        fs::write(&gz_path, gzip_bytes(b"line1\nline2\n")).unwrap();
        std::os::unix::fs::symlink(outside.path(), workspace.path().join(".loglayer")).unwrap();

        let result = materialize_gzip_with_temp(&gz_path, Some(workspace.path()), temp_base.path())
            .expect("workspace .loglayer 为符号链接时应回退安全临时目录");
        assert!(
            result.starts_with(temp_base.path()),
            "回退缓存应位于安全临时目录内: {}",
            result.display()
        );
        assert_eq!(fs::read(&result).unwrap(), b"line1\nline2\n");
        assert_eq!(
            fs::read_dir(outside.path()).unwrap().count(),
            0,
            "不得向工作区 .loglayer 符号链接目标写入缓存"
        );
        assert!(fs::symlink_metadata(workspace.path().join(".loglayer"))
            .unwrap()
            .file_type()
            .is_symlink());
    }

    #[cfg(unix)]
    #[test]
    fn preplanted_symlink_cache_entry_is_replaced_not_followed() {
        use std::os::unix::fs::symlink;
        let temp_base = tempfile::tempdir().unwrap();
        let outside = tempfile::tempdir().unwrap();
        let workspace = tempfile::tempdir().unwrap();
        let gz_path = workspace.path().join("app.log.gz");
        fs::write(&gz_path, gzip_bytes(b"line1\n")).unwrap();
        let (source_id, snapshot) = source_ids(&gz_path);
        let cache_dir = workspace.path().join(".loglayer").join("decompressed");
        fs::create_dir_all(&cache_dir).unwrap();
        let target = cache_dir.join(format!("{source_id}-{snapshot}.log"));
        let secret = outside.path().join("secret.txt");
        fs::write(&secret, b"TOP SECRET OUTSIDE FILE\n").unwrap();
        symlink(&secret, &target).unwrap();

        let result = materialize_gzip_with_temp(&gz_path, Some(workspace.path()), temp_base.path())
            .expect("预置符号链接缓存条目不得阻止正常解压");
        assert_eq!(result, target);
        assert!(
            !fs::symlink_metadata(&result)
                .unwrap()
                .file_type()
                .is_symlink(),
            "缓存条目必须是重新生成的普通文件，不得保留符号链接"
        );
        assert_eq!(fs::read(&result).unwrap(), b"line1\n");
        assert_eq!(
            fs::read(&secret).unwrap(),
            b"TOP SECRET OUTSIDE FILE\n",
            "外部目标文件不得被读取或改写"
        );
    }

    #[test]
    fn decompresses_concatenated_gzip_members() {
        let tmp = tempfile::tempdir().unwrap();
        let gz_path = tmp.path().join("multi.log.gz");
        let mut bytes = Vec::new();
        for member in [b"member1 line\n".as_slice(), b"member2 line\n".as_slice()] {
            let mut enc = GzEncoder::new(Vec::new(), Compression::default());
            enc.write_all(member).unwrap();
            bytes.extend_from_slice(&enc.finish().unwrap());
        }
        fs::write(&gz_path, bytes).unwrap();
        let target = materialize_gzip(&gz_path, Some(tmp.path())).unwrap();
        assert_eq!(fs::read(target).unwrap(), b"member1 line\nmember2 line\n");
    }
}
