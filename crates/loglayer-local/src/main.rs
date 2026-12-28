mod access;
mod cache;
mod conversion;
mod display_view;
mod export_view;
mod host;
mod rpc;
mod state;
mod watch;

use access::{url_with_token, AccessPolicy};
use axum::middleware::{self, Next};
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use axum::{http::StatusCode, Json, Router};
use serde_json::{json, Value};
use state::AppState;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;

#[cfg(feature = "embed-frontend")]
mod embedded {
    include!(concat!(env!("OUT_DIR"), "/embedded_assets.rs"));

    pub fn lookup(path: &str) -> Option<(&'static [u8], &'static str)> {
        let rel = path.trim_start_matches('/');
        let rel = if rel.is_empty() { "index.html" } else { rel };
        EMBEDDED_FILES
            .iter()
            .find(|(name, _, _)| *name == rel)
            .map(|(_, bytes, mime)| (*bytes, *mime))
    }
}

pub(crate) fn get_platform_name() -> String {
    std::env::consts::OS
        .chars()
        .next()
        .map(|c| c.to_uppercase().to_string() + &std::env::consts::OS[1..])
        .unwrap_or_else(|| "Unknown".into())
}

async fn health() -> Json<Value> {
    Json(json!({
        "status": "ok",
        "version": env!("CARGO_PKG_VERSION"),
        "protocolVersion": loglayer_protocol::RPC_PROTOCOL_VERSION,
        "platform": get_platform_name(),
    }))
}

// ---------------- directory / search helpers shared with host RPC ----------------

pub(crate) use access::expand_tilde;
pub(crate) fn list_directory_items(folder_path: &str) -> Vec<Value> {
    let path = expand_tilde(folder_path);
    let path = if path.as_os_str().is_empty() {
        PathBuf::from("/")
    } else {
        path
    };
    let mut items = Vec::new();
    if let Ok(entries) = fs::read_dir(&path) {
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().to_string();
            if name == ".loglayer" {
                continue;
            }
            let abs = entry.path();
            let Ok(meta) = entry.metadata() else { continue };
            let is_dir = meta.is_dir();
            items.push(json!({
                "name": name,
                "path": abs.to_string_lossy(),
                "isDir": is_dir,
                "size": if is_dir { 0 } else { meta.len() },
            }));
        }
    }
    items.sort_by(|a, b| {
        let ad = a.get("isDir").and_then(Value::as_bool).unwrap_or(false);
        let bd = b.get("isDir").and_then(Value::as_bool).unwrap_or(false);
        bd.cmp(&ad).then_with(|| {
            a.get("name")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_lowercase()
                .cmp(&b.get("name").and_then(Value::as_str).unwrap_or("").to_lowercase())
        })
    });
    items
}

pub(crate) fn collect_log_files(folder: &Path, out: &mut Vec<Value>) {
    let Ok(entries) = fs::read_dir(folder) else { return };
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().to_string();
        if name == ".loglayer" {
            continue;
        }
        let path = entry.path();
        let Ok(meta) = entry.metadata() else { continue };
        if meta.is_dir() {
            collect_log_files(&path, out);
        } else {
            let lower = name.to_lowercase();
            if lower.ends_with(".log")
                || lower.ends_with(".txt")
                || lower.ends_with(".json")
                || lower.ends_with(".jsonl")
                || lower.ends_with(".csv")
                || lower.ends_with(".md")
                || lower.ends_with(".gz")
                || !name.contains('.')
            {
                out.push(json!({
                    "name": name,
                    "path": path.to_string_lossy(),
                    "size": meta.len(),
                }));
            }
        }
    }
}

/// 递归收集工作区可搜索日志文件，最多写入 `max_files` 个；
/// 返回 `true` 表示存在因达到上限而未收集的日志文件（调用方必须向用户标记结果不完整），
/// 恰好等于上限且无更多日志时返回 `false`。
pub(crate) fn walk_workspace_files(root: &Path, out: &mut Vec<PathBuf>, max_files: usize) -> bool {
    let Ok(entries) = fs::read_dir(root) else {
        return false;
    };
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().to_string();
        if name == ".loglayer" || name == ".git" || name == "node_modules" {
            continue;
        }
        let path = entry.path();
        let Ok(meta) = entry.metadata() else { continue };
        if meta.is_dir() {
            if walk_workspace_files(&path, out, max_files) {
                return true;
            }
        } else if meta.is_file() {
            let lower = name.to_lowercase();
            let searchable = lower.ends_with(".log")
                || lower.ends_with(".txt")
                || lower.ends_with(".json")
                || lower.ends_with(".jsonl")
                || lower.ends_with(".csv")
                || lower.ends_with(".md")
                || lower.ends_with(".gz")
                || !name.contains('.');
            if searchable {
                if out.len() >= max_files {
                    return true;
                }
                out.push(path);
            }
        }
    }
    false
}

pub(crate) fn simple_hash(text: &str) -> String {
    let mut hash: u64 = 0xcbf29ce484222325;
    for b in text.as_bytes() {
        hash ^= *b as u64;
        hash = hash.wrapping_mul(0x100000001b3);
    }
    format!("{hash:016x}")
}

async fn serve_fallback() -> Response {
    (StatusCode::NOT_FOUND, "Not Found").into_response()
}

/// 旧 REST/WS 兼容路由已移除：统一返回 404，避免被 SPA fallback 吞掉。
async fn reject_removed_legacy_http(request: axum::extract::Request, next: Next) -> Response {
    let path = request.uri().path();
    if path == "/ws" || path == "/api" || path.starts_with("/api/") {
        return serve_fallback().await;
    }
    next.run(request).await
}

#[cfg(feature = "embed-frontend")]
async fn serve_embedded(uri: axum::http::Uri) -> Response {
    use axum::http::header;
    let path = uri.path();
    let found = embedded::lookup(path).or_else(|| {
        if !path.rsplit('/').next().unwrap_or("").contains('.') {
            embedded::lookup("index.html")
        } else {
            None
        }
    });
    match found {
        Some((bytes, mime)) => ([(header::CONTENT_TYPE, mime)], bytes).into_response(),
        None => serve_fallback().await,
    }
}

/// IPv6 字面量在 listen 地址与 HTTP URL 中必须用方括号包裹；保留已带方括号的输入。
fn format_host_for_url(host: &str) -> String {
    let trimmed = host.trim();
    if trimmed.starts_with('[') && trimmed.ends_with(']') {
        return trimmed.to_string();
    }
    if trimmed.contains(':') {
        format!("[{trimmed}]")
    } else {
        trimmed.to_string()
    }
}

fn format_listen_addr(host: &str, port: u16) -> String {
    format!("{}:{}", format_host_for_url(host), port)
}

/// 浏览器访问地址中的主机：未指定地址映射到回环 IPv4/IPv6。
fn format_url_host(host: &str) -> String {
    let trimmed = host.trim();
    if trimmed == "0.0.0.0" {
        "127.0.0.1".to_string()
    } else if matches!(trimmed, "::" | "[::]") {
        "[::1]".to_string()
    } else {
        format_host_for_url(trimmed)
    }
}

const CLI_USAGE: &str = "Usage: loglayer [--port PORT] [--host HOST] [--no-browser] [--token TOKEN] [--read-only] [--allowed-root DIR]... [--] [paths...]";

#[derive(Debug, Default, PartialEq, Eq)]
struct CliArgs {
    port: u16,
    host: String,
    no_browser: bool,
    token: Option<String>,
    read_only: bool,
    allowed_roots: Vec<String>,
    paths: Vec<String>,
}

#[derive(Debug, PartialEq, Eq)]
enum CliAction {
    Run(CliArgs),
    Version,
    Help,
}

fn take_option_value(
    flag: &str,
    inline: Option<String>,
    iter: &mut impl Iterator<Item = String>,
) -> Result<String, String> {
    if let Some(value) = inline {
        return Ok(value);
    }
    match iter.next() {
        // 下一个 token 仍是选项（如 `--token --read-only`）时按缺值拒绝，
        // 避免把安全开关当作值吞掉导致只读/白名单配置静默失效。
        Some(value) if !value.starts_with("--") && value != "--" => Ok(value),
        _ => Err(format!("option {flag} requires a value")),
    }
}

fn reject_inline_value(flag: &str, inline: &Option<String>) -> Result<(), String> {
    if inline.is_some() {
        return Err(format!("option {flag} does not take a value"));
    }
    Ok(())
}

/// 严格解析 CLI 参数（兼容 argparse 的 `--flag=value` / `--flag value` 与 `--` 分隔符）；
/// 未知选项、缺值、非法端口返回可读错误，由调用方打印并退出码 2，避免安全配置被静默忽略。
fn parse_cli_args<I>(args: I) -> Result<CliAction, String>
where
    I: IntoIterator<Item = String>,
{
    let mut parsed = CliArgs {
        port: 12345,
        host: String::from("127.0.0.1"),
        ..Default::default()
    };
    let mut iter = args.into_iter();
    let mut positional_only = false;
    while let Some(arg) = iter.next() {
        if positional_only {
            parsed.paths.push(arg);
            continue;
        }
        if arg == "--" {
            positional_only = true;
            continue;
        }
        if let Some(body) = arg.strip_prefix("--") {
            let (name, inline) = match body.split_once('=') {
                Some((name, value)) => (name, Some(value.to_string())),
                None => (body, None),
            };
            match name {
                "port" => {
                    let value = take_option_value("--port", inline, &mut iter)?;
                    parsed.port = value
                        .parse::<u16>()
                        .map_err(|_| format!("invalid value for --port: {value}"))?;
                }
                "host" => {
                    parsed.host = take_option_value("--host", inline, &mut iter)?;
                }
                "token" => {
                    parsed.token = Some(take_option_value("--token", inline, &mut iter)?);
                }
                "allowed-root" => {
                    parsed.allowed_roots.push(take_option_value(
                        "--allowed-root",
                        inline,
                        &mut iter,
                    )?);
                }
                "no-browser" => {
                    reject_inline_value("--no-browser", &inline)?;
                    parsed.no_browser = true;
                }
                "read-only" => {
                    reject_inline_value("--read-only", &inline)?;
                    parsed.read_only = true;
                }
                "version" => {
                    reject_inline_value("--version", &inline)?;
                    return Ok(CliAction::Version);
                }
                "help" => {
                    reject_inline_value("--help", &inline)?;
                    return Ok(CliAction::Help);
                }
                _ => return Err(format!("unknown option: --{name}")),
            }
            continue;
        }
        if arg == "-h" {
            return Ok(CliAction::Help);
        }
        if arg == "-p" {
            let value = take_option_value("-p", None, &mut iter)?;
            parsed.port = value
                .parse::<u16>()
                .map_err(|_| format!("invalid value for --port: {value}"))?;
            continue;
        }
        if arg.starts_with('-') && arg != "-" {
            return Err(format!("unknown option: {arg}"));
        }
        parsed.paths.push(arg);
    }
    Ok(CliAction::Run(parsed))
}

#[tokio::main]
async fn main() {
    let cli = match parse_cli_args(std::env::args().skip(1)) {
        Ok(CliAction::Run(cli)) => cli,
        Ok(CliAction::Version) => {
            println!("{}", env!("CARGO_PKG_VERSION"));
            return;
        }
        Ok(CliAction::Help) => {
            println!("{CLI_USAGE}");
            return;
        }
        Err(message) => {
            eprintln!("[CLI] {message}");
            eprintln!("{CLI_USAGE}");
            std::process::exit(2);
        }
    };
    let CliArgs {
        port,
        host,
        no_browser,
        token,
        read_only,
        allowed_roots,
        paths,
    } = cli;
    let _ = loglayer_core::parallel::configure_worker_limit(4);
    loglayer_core::text_validation::cleanup_startup_conversions();
    let policy = AccessPolicy::resolve(&host, token, read_only, allowed_roots);
    let mut allowed_paths: Vec<String> = Vec::with_capacity(paths.len());
    for raw in paths {
        if !policy.path_allowed(&raw) {
            eprintln!("[CLI] Path outside allowed roots: {}", raw);
            continue;
        }
        let expanded = expand_tilde(&raw);
        if expanded.is_file()
            && !expanded
                .extension()
                .and_then(|e| e.to_str())
                .map(|e| e.eq_ignore_ascii_case("gz"))
                .unwrap_or(false)
        {
            match loglayer_core::text_validation::validate_log_file(&expanded, None) {
                Ok(inspection) if inspection.status == "valid" => {}
                Ok(inspection) => {
                    let code = match inspection.status.as_str() {
                        "binary" => "binary_file",
                        "encoding_mismatch" => "encoding_mismatch",
                        _ => "invalid_text_file",
                    };
                    eprintln!("[CLI] Invalid log file: {} ({code})", raw);
                    std::process::exit(1);
                }
                Err(error) => {
                    eprintln!("[CLI] Invalid log file: {} ({error})", raw);
                    std::process::exit(1);
                }
            }
        }
        allowed_paths.push(raw);
    }
    let paths = allowed_paths;
    let state = Arc::new(AppState::new());
    state.set_access_policy(policy.clone());
    let workspace_host = host::WorkspaceHost::spawn(state.clone());
    let rpc_router = rpc::rpc_router(workspace_host.clone());
    if !paths.is_empty() {
        *state.pending_cli_paths.lock().unwrap() = paths.clone();
    }
    let api = Router::new()
        .route("/health", get(health))
        .merge(rpc_router);
    #[cfg(feature = "embed-frontend")]
    let app = api
        .fallback(serve_embedded)
        .layer(middleware::from_fn(reject_removed_legacy_http));

    #[cfg(not(feature = "embed-frontend"))]
    let app = {
        let mut web_dir = std::env::var("LOGLAYER_WEB_DIR")
            .map(PathBuf::from)
            .unwrap_or_else(|_| {
                if PathBuf::from("dist/index.html").exists() {
                    PathBuf::from("dist")
                } else {
                    PathBuf::from("frontend/dist")
                }
            });
        if !web_dir.exists() {
            if let Ok(exe) = std::env::current_exe() {
                if let Some(dir) = exe.parent() {
                    for name in ["www", "dist"] {
                        let candidate = dir.join(name);
                        if candidate.exists() {
                            web_dir = candidate;
                            break;
                        }
                    }
                }
            }
        }
        if web_dir.exists() {
            let index = web_dir.join("index.html");
            let serve_dir = tower_http::services::ServeDir::new(&web_dir)
                .not_found_service(tower_http::services::ServeFile::new(&index));
            api.fallback_service(serve_dir)
                .layer(middleware::from_fn(reject_removed_legacy_http))
        } else {
            api.fallback(serve_fallback)
                .layer(middleware::from_fn(reject_removed_legacy_http))
        }
    };
    let addr = format_listen_addr(&host, port);
    let listener = match tokio::net::TcpListener::bind(&addr).await {
        Ok(l) => l,
        Err(err) => {
            eprintln!("[LogLayer] failed to bind {addr}: {err}");
            std::process::exit(1);
        }
    };
    let url_host = format_url_host(&host);
    // `--port 0` 由系统分配临时端口；日志/令牌 URL/浏览器打开必须使用实际绑定端口。
    let actual_port = listener.local_addr().map(|addr| addr.port()).unwrap_or(port);
    let base_url = format!("http://{url_host}:{actual_port}");
    let access_url = url_with_token(&base_url, policy.token.as_deref());
    eprintln!("[LogLayer] native host listening on {base_url}");
    if policy.generated_token {
        eprintln!(
            "[Access] Non-loopback host without --token; generated access token is embedded in the URL."
        );
    }
    if policy.token.is_some() {
        eprintln!("[Access] Token required; open {access_url}");
    }
    if !no_browser {
        #[cfg(target_os = "windows")]
        let _ = std::process::Command::new("cmd").args(["/C", "start", "", &access_url]).spawn();
        #[cfg(target_os = "macos")]
        let _ = std::process::Command::new("open").arg(&access_url).spawn();
        #[cfg(all(unix, not(target_os = "macos")))]
        let _ = std::process::Command::new("xdg-open").arg(&access_url).spawn();
    }
    axum::serve(listener, app).await.expect("server");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ipv6_hosts_are_bracketed_in_listen_and_url_addresses() {
        assert_eq!(format_host_for_url("127.0.0.1"), "127.0.0.1");
        assert_eq!(format_host_for_url("localhost"), "localhost");
        assert_eq!(format_host_for_url("::1"), "[::1]");
        assert_eq!(format_host_for_url("[::1]"), "[::1]");
        assert_eq!(format_listen_addr("::1", 12345), "[::1]:12345");
        assert_eq!(format_url_host("::1"), "[::1]");
        assert_eq!(format_url_host("0.0.0.0"), "127.0.0.1");
        assert_eq!(format_url_host("::"), "[::1]");
        assert_eq!(format_url_host("[::]"), "[::1]");
    }

    fn parse(args: &[&str]) -> Result<CliAction, String> {
        parse_cli_args(args.iter().map(|s| s.to_string()))
    }

    #[test]
    fn cli_parses_equals_and_space_syntax_consistently() {
        let parsed = parse(&[
            "--port=0",
            "--host=0.0.0.0",
            "--no-browser",
            "--token=secret-token",
            "--read-only",
            "--allowed-root=/data",
            "--allowed-root",
            "/logs",
            "app.log",
        ])
        .unwrap();
        assert_eq!(
            parsed,
            CliAction::Run(CliArgs {
                port: 0,
                host: "0.0.0.0".into(),
                no_browser: true,
                token: Some("secret-token".into()),
                read_only: true,
                allowed_roots: vec!["/data".into(), "/logs".into()],
                paths: vec!["app.log".into()],
            })
        );

        // 显式空令牌仍需保留 Some("") 以覆盖 LOGLAYER_TOKEN（裁剪为空后视为未配置）。
        let empty_token = parse(&["--token="]).unwrap();
        assert_eq!(
            empty_token,
            CliAction::Run(CliArgs {
                port: 12345,
                host: "127.0.0.1".into(),
                token: Some(String::new()),
                ..Default::default()
            })
        );

        // 短选项兼容与重复选项后者生效（argparse 语义）。
        let short = parse(&["-p", "0", "--port=12346", "--token=a", "--token=b"]).unwrap();
        assert_eq!(
            short,
            CliAction::Run(CliArgs {
                port: 12346,
                host: "127.0.0.1".into(),
                token: Some("b".into()),
                ..Default::default()
            })
        );
        assert_eq!(parse(&["--help"]).unwrap(), CliAction::Help);
        assert_eq!(parse(&["-h"]).unwrap(), CliAction::Help);
        assert_eq!(parse(&["--version"]).unwrap(), CliAction::Version);
    }

    #[test]
    fn cli_rejects_unknown_missing_and_invalid_options() {
        let error = |args: &[&str]| parse(args).unwrap_err();
        assert_eq!(error(&["--unknown"]), "unknown option: --unknown");
        assert_eq!(error(&["-x"]), "unknown option: -x");
        assert_eq!(
            error(&["--no-browser=true"]),
            "option --no-browser does not take a value"
        );
        assert_eq!(
            error(&["--read-only=1"]),
            "option --read-only does not take a value"
        );
        assert_eq!(
            error(&["--version=1"]),
            "option --version does not take a value"
        );
        assert_eq!(error(&["--port"]), "option --port requires a value");
        assert_eq!(error(&["--port", "abc"]), "invalid value for --port: abc");
        assert_eq!(error(&["--port=65536"]), "invalid value for --port: 65536");
        assert_eq!(error(&["-p", "-1"]), "invalid value for --port: -1");
        assert_eq!(error(&["--host"]), "option --host requires a value");
        assert_eq!(error(&["--token"]), "option --token requires a value");
        assert_eq!(
            error(&["--token", "--read-only"]),
            "option --token requires a value"
        );
        assert_eq!(
            error(&["--allowed-root"]),
            "option --allowed-root requires a value"
        );
        assert_eq!(
            error(&["--allowed-root", "--port", "0"]),
            "option --allowed-root requires a value"
        );
    }

    #[test]
    fn cli_double_dash_treats_rest_as_paths() {
        assert_eq!(
            parse(&["--read-only", "--", "--weird.log", "-x.log", "--"]).unwrap(),
            CliAction::Run(CliArgs {
                port: 12345,
                host: "127.0.0.1".into(),
                read_only: true,
                paths: vec!["--weird.log".into(), "-x.log".into(), "--".into()],
                ..Default::default()
            })
        );
    }

    #[test]
    fn walk_workspace_files_reports_truncation_only_when_extra_file_exists() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir(dir.path().join("nested")).unwrap();
        std::fs::write(dir.path().join("a.log"), "a\n").unwrap();
        std::fs::write(dir.path().join("nested").join("b.log"), "b\n").unwrap();
        std::fs::write(dir.path().join("notes.bin"), "ignored\n").unwrap();

        let mut all = Vec::new();
        let capped = walk_workspace_files(dir.path(), &mut all, 2);
        assert!(!capped, "恰好达到上限且没有更多日志不算截断");
        assert_eq!(all.len(), 2);

        let mut limited = Vec::new();
        let capped = walk_workspace_files(dir.path(), &mut limited, 1);
        assert!(capped, "存在超过上限的日志文件时必须报告截断");
        assert_eq!(limited.len(), 1);
    }
}
