//! CLI `--host ::1` 的监听/访问 URL 必须用方括号包裹 IPv6 字面量。

use std::io::{BufRead, BufReader};
use std::process::{Command, Stdio};
use std::sync::mpsc;
use std::time::Duration;

#[test]
fn ipv6_loopback_host_prints_bracketed_url() {
    let mut child = Command::new(env!("CARGO_BIN_EXE_loglayer"))
        .args(["--no-browser", "--host", "::1", "--port", "0"])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn loglayer binary");
    let stderr = child.stderr.take().expect("capture stderr");
    let (tx, rx) = mpsc::channel();
    let reader = std::thread::spawn(move || {
        let reader = BufReader::new(stderr);
        for line in reader.lines() {
            let Ok(line) = line else { break };
            if line.contains("listening on") || line.contains("failed to bind") {
                let _ = tx.send(line);
                break;
            }
        }
    });
    let line = match rx.recv_timeout(Duration::from_secs(15)) {
        Ok(line) => line,
        Err(_) => {
            let _ = child.kill();
            let _ = child.wait();
            panic!("未在 15s 内看到 IPv6 启动日志");
        }
    };
    let _ = child.kill();
    let _ = child.wait();
    let _ = reader.join();
    if line.contains("failed to bind") {
        // 极端环境无 IPv6 回环时跳过 URL 断言；核心格式化逻辑由 main.rs 单测覆盖。
        return;
    }
    let url = line
        .split("listening on")
        .nth(1)
        .map(str::trim)
        .unwrap_or_else(|| panic!("监听日志缺少 URL: {line}"));
    assert!(
        url.starts_with("http://[::1]:"),
        "IPv6 主机在 URL 中必须用方括号包裹: {line}"
    );
    let port: u16 = url
        .rsplit_once(':')
        .and_then(|(_, port)| port.trim().parse().ok())
        .unwrap_or_else(|| panic!("无法解析端口: {line}"));
    assert!(port > 0);
}
