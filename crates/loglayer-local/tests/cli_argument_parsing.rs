//! CLI 参数解析：兼容 argparse 的 `--flag=value` 形式，并对未知/缺值/非法参数快速失败（退出码 2）。

use std::io::{BufRead, BufReader};
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::sync::mpsc;
use std::time::{Duration, Instant};

/// 启动二进制并收集 stderr，直到出现 `[LogLayer] listening on` 或超时；
/// 随后短暂收集紧随监听日志之后的 `[Access]` 提示行。
fn spawn_until_listening(args: &[String]) -> (Child, Vec<String>) {
    let mut child = Command::new(env!("CARGO_BIN_EXE_loglayer"))
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn loglayer binary");
    let stderr = child.stderr.take().expect("capture stderr");
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        for line in BufReader::new(stderr).lines().map_while(Result::ok) {
            if tx.send(line).is_err() {
                break;
            }
        }
    });
    let deadline = Instant::now() + Duration::from_secs(15);
    let mut lines = Vec::new();
    loop {
        let remaining = deadline.saturating_duration_since(Instant::now());
        match rx.recv_timeout(remaining) {
            Ok(line) => {
                let listening = line.contains("listening on");
                lines.push(line);
                if listening {
                    break;
                }
            }
            Err(_) => {
                let _ = child.kill();
                let _ = child.wait();
                panic!("未在 15s 内看到 [LogLayer] listening 日志: {args:?} lines={lines:?}");
            }
        }
    }
    while let Ok(line) = rx.recv_timeout(Duration::from_millis(150)) {
        lines.push(line);
    }
    (child, lines)
}

/// 等待子进程退出（超时则 kill 并返回 None）。
fn wait_for_exit(child: &mut Child, timeout: Duration) -> Option<std::process::ExitStatus> {
    let deadline = Instant::now() + timeout;
    loop {
        if let Some(status) = child.try_wait().expect("try_wait") {
            return Some(status);
        }
        if Instant::now() >= deadline {
            let _ = child.kill();
            let _ = child.wait();
            return None;
        }
        std::thread::sleep(Duration::from_millis(25));
    }
}

/// 收集子进程完整 stderr 直到退出。
fn collect_stderr(child: &mut Child) -> String {
    let stderr = child.stderr.take().expect("capture stderr");
    let mut out = String::new();
    for line in BufReader::new(stderr).lines().map_while(Result::ok) {
        out.push_str(&line);
        out.push('\n');
    }
    out
}

fn valid_log_file(dir: &Path, name: &str) -> String {
    let path = dir.join(name);
    std::fs::write(&path, "2024-01-15 10:00:00 INFO cli arg test\n").unwrap();
    path.to_string_lossy().to_string()
}

#[test]
fn equals_syntax_enforces_token_read_only_and_allowed_roots() {
    let root = tempfile::tempdir().unwrap();
    let outside_dir = tempfile::tempdir().unwrap();
    let outside = valid_log_file(outside_dir.path(), "secret.log");
    let args = vec![
        "--no-browser".to_string(),
        "--port".to_string(),
        "0".to_string(),
        format!("--allowed-root={}", root.path().display()),
        "--token=secret-token".to_string(),
        "--read-only=true".to_string(),
        outside.clone(),
    ];
    // `--read-only` 不接受内联值，应快速失败（argparse 语义），而不是静默忽略值继续运行。
    let mut child = Command::new(env!("CARGO_BIN_EXE_loglayer"))
        .args(&args)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn loglayer binary");
    let status = wait_for_exit(&mut child, Duration::from_secs(10));
    let stderr = collect_stderr(&mut child);
    let status =
        status.unwrap_or_else(|| panic!("--read-only=true 应快速报错退出，stderr={stderr}"));
    assert_eq!(
        status.code(),
        Some(2),
        "非法参数应以退出码 2 失败: {stderr}"
    );
    assert!(
        stderr.contains("--read-only"),
        "错误信息应指出 --read-only 不接受值: {stderr}"
    );

    // 合法的等号形式：`--allowed-root=...` 与 `--token=...` 必须生效。
    let args = vec![
        "--no-browser".to_string(),
        "--port".to_string(),
        "0".to_string(),
        format!("--allowed-root={}", root.path().display()),
        "--token=secret-token".to_string(),
        outside.clone(),
    ];
    let (mut child, lines) = spawn_until_listening(&args);
    let _ = child.kill();
    let _ = child.wait();
    let stderr = lines.join("\n");
    assert!(
        stderr.contains(&format!("[CLI] Path outside allowed roots: {outside}")),
        "等号形式的 --allowed-root 必须限制 CLI 路径白名单: {stderr}"
    );
    assert!(
        stderr.contains("token=secret-token"),
        "等号形式的 --token 必须启用令牌鉴权: {stderr}"
    );
    assert!(
        stderr.contains("Token required"),
        "启用令牌后启动日志必须提示需要令牌: {stderr}"
    );
}

#[test]
fn invalid_and_unknown_options_exit_with_code_two() {
    let cases: &[(&[&str], &str)] = &[
        (&["--port=not-a-number"], "--port"),
        (&["--port", "not-a-number"], "--port"),
        (&["--port", "70000"], "--port"),
        (&["--token"], "--token"),
        (&["--token", "--read-only"], "--token"),
        (&["--allowed-root"], "--allowed-root"),
        (&["--host"], "--host"),
        (&["--unknown-flag"], "--unknown-flag"),
    ];
    for (extra, expected_fragment) in cases {
        let mut args = vec!["--no-browser"];
        args.extend_from_slice(extra);
        let mut child = Command::new(env!("CARGO_BIN_EXE_loglayer"))
            .args(&args)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .spawn()
            .expect("spawn loglayer binary");
        let status = wait_for_exit(&mut child, Duration::from_secs(5));
        let stderr = collect_stderr(&mut child);
        let status = status.unwrap_or_else(|| {
            panic!("参数 {extra:?} 应快速报错退出而不是启动服务，stderr={stderr}")
        });
        assert_eq!(
            status.code(),
            Some(2),
            "参数 {extra:?} 应以退出码 2 失败: {stderr}"
        );
        assert!(
            stderr.contains(expected_fragment),
            "参数 {extra:?} 的错误信息应包含 {expected_fragment}: {stderr}"
        );
    }
}

#[test]
fn double_dash_allows_paths_starting_with_dashes() {
    let dir = tempfile::tempdir().unwrap();
    let log = valid_log_file(dir.path(), "--weird.log");
    let args = vec![
        "--no-browser".to_string(),
        "--port".to_string(),
        "0".to_string(),
        "--".to_string(),
        log.clone(),
    ];
    let (mut child, lines) = spawn_until_listening(&args);
    let _ = child.kill();
    let _ = child.wait();
    let stderr = lines.join("\n");
    assert!(
        !stderr.contains("Invalid log file"),
        "`--` 之后的路径应按位置参数接受: {stderr}"
    );
}
