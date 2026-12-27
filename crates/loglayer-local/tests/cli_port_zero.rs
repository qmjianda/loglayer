//! CLI `--port 0` 应打印实际绑定的临时端口，而不是 0。

use std::io::{BufRead, BufReader};
use std::process::{Command, Stdio};
use std::sync::mpsc;
use std::time::Duration;

#[test]
fn port_zero_reports_actual_bound_port() {
    let mut child = Command::new(env!("CARGO_BIN_EXE_loglayer"))
        .args(["--no-browser", "--port", "0"])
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
            if line.contains("listening on") {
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
            panic!("未在 15s 内看到 [LogLayer] listening 日志");
        }
    };
    let _ = child.kill();
    let _ = child.wait();
    let _ = reader.join();
    let url = line
        .split("listening on")
        .nth(1)
        .map(str::trim)
        .unwrap_or_else(|| panic!("监听日志缺少 URL: {line}"));
    let port: u16 = url
        .rsplit_once(':')
        .and_then(|(_, port)| port.trim().parse().ok())
        .unwrap_or_else(|| panic!("无法从监听日志解析端口: {line}"));
    assert!(
        port > 0,
        "--port 0 应报告系统分配的实际端口，而不是 0: {line}"
    );
}
