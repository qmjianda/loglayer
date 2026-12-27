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
    fs::create_dir_all(parent)?;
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
    fs::create_dir_all(cache_dir)?;
    let target = cache_dir.join(format!("{source_id}-{snapshot}.log"));
    if !target.is_file() {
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
    let (source_id, snapshot) = source_ids(source_path);
    let primary_dir = workspace_dir
        .map(|w| w.join(".loglayer").join("decompressed"))
        .unwrap_or_else(|| std::env::temp_dir().join("loglayer-decompressed"));
    let loglayer_dir = primary_dir
        .parent()
        .filter(|parent| parent.file_name().and_then(|name| name.to_str()) == Some(".loglayer"))
        .map(Path::to_path_buf);
    let loglayer_existed = loglayer_dir.as_ref().map(|dir| dir.exists()).unwrap_or(false);
    let dir_existed = primary_dir.exists();
    match prepare_in_dir(source_path, &primary_dir, &source_id, &snapshot) {
        Ok(path) => Ok(path),
        Err(err) => {
            if !dir_existed {
                let _ = fs::remove_dir(&primary_dir);
                if !loglayer_existed {
                    if let Some(dir) = &loglayer_dir {
                        let _ = fs::remove_dir(dir);
                    }
                }
            }
            // 仅 I/O 不可写时回退系统临时目录；损坏 gzip 直接报错。
            if matches!(err, CoreError::Io(_)) {
                let fallback = std::env::temp_dir().join("loglayer-decompressed");
                prepare_in_dir(source_path, &fallback, &source_id, &snapshot)
            } else {
                Err(err)
            }
        }
    }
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
