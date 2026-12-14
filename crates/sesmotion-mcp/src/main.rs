//! Stdio and Streamable HTTP entrypoint for the `sesmotion-mcp` server.

use std::collections::HashMap;
use std::io::{self, BufRead, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::thread;

use serde_json::{json, Value};
use sesmotion_mcp::McpServer;

#[derive(Clone)]
enum JobStatus {
    Running,
    Done(String),
    Error(String),
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.iter().any(|a| a == "--help" || a == "-h") {
        println!(
            "sesmotion-mcp {}\nUsage:\n  sesmotion-mcp              Start stdio MCP server\n  sesmotion-mcp --http ADDR  Start streamable HTTP MCP server",
            env!("CARGO_PKG_VERSION")
        );
        return;
    }
    if args.iter().any(|a| a == "--version" || a == "-V") {
        println!("sesmotion-mcp {}", env!("CARGO_PKG_VERSION"));
        return;
    }
    if let Some(pos) = args.iter().position(|a| a == "--http") {
        let addr = args
            .get(pos + 1)
            .cloned()
            .unwrap_or_else(|| "0.0.0.0:8080".to_owned());
        run_http_server(&addr);
    } else if args.len() > 1 {
        eprintln!("unknown argument '{}'; pass --help for usage", args[1]);
        std::process::exit(1);
    } else {
        run_stdio_server();
    }
}

fn run_stdio_server() {
    let stdin = io::stdin();
    let stdout = io::stdout();
    let mut out = io::BufWriter::new(stdout.lock());
    let mut server = McpServer::new();

    for line in stdin.lock().lines() {
        let Ok(line) = line else {
            break;
        };
        if let Some(resp) = server.handle_line(&line) {
            if writeln!(out, "{resp}").is_err() || out.flush().is_err() {
                break;
            }
        }
    }
}

fn run_http_server(addr: &str) {
    let listener = match TcpListener::bind(addr) {
        Ok(l) => l,
        Err(e) => {
            eprintln!("failed to bind {addr}: {e}");
            std::process::exit(1);
        }
    };
    let auth_token = std::env::var("SESMOTION_AUTH_TOKEN").ok();
    let workspace_root = std::env::var("SESMOTION_WORKSPACE_ROOT")
        .map(PathBuf::from)
        .unwrap_or_else(|_| std::env::temp_dir().join("sesmotion-workspaces"));
    let servers: Arc<Mutex<HashMap<String, McpServer>>> = Arc::new(Mutex::new(HashMap::new()));
    let jobs: Arc<Mutex<HashMap<String, JobStatus>>> = Arc::new(Mutex::new(HashMap::new()));

    eprintln!("sesmotion-mcp listening on http://{addr}");
    for stream in listener.incoming().flatten() {
        let auth = auth_token.clone();
        let root = workspace_root.clone();
        let servers_ref = Arc::clone(&servers);
        let jobs_ref = Arc::clone(&jobs);
        thread::spawn(move || {
            handle_http_client(stream, auth.as_deref(), &root, &servers_ref, &jobs_ref);
        });
    }
}

fn handle_http_client(
    mut stream: TcpStream,
    expected_token: Option<&str>,
    workspace_root: &std::path::Path,
    servers: &Arc<Mutex<HashMap<String, McpServer>>>,
    jobs: &Arc<Mutex<HashMap<String, JobStatus>>>,
) {
    let mut buf = [0u8; 8192];
    let Ok(n) = stream.read(&mut buf) else {
        return;
    };
    if n == 0 {
        return;
    }
    let raw = String::from_utf8_lossy(&buf[..n]);
    let Some((head, initial_body)) = raw.split_once("\r\n\r\n") else {
        return;
    };
    let mut lines = head.lines();
    let Some(request_line) = lines.next() else {
        return;
    };
    let mut parts = request_line.split_whitespace();
    let method = parts.next().unwrap_or("");
    let path = parts.next().unwrap_or("/");

    let mut headers: HashMap<String, String> = HashMap::new();
    for line in lines {
        if let Some((k, v)) = line.split_once(':') {
            headers.insert(k.trim().to_ascii_lowercase(), v.trim().to_owned());
        }
    }

    if let Some(token) = expected_token {
        let auth = headers
            .get("authorization")
            .map(String::as_str)
            .unwrap_or("");
        if auth != format!("Bearer {token}") {
            write_http_json(
                &mut stream,
                "401 Unauthorized",
                &json!({"error": "unauthorized"}),
            );
            return;
        }
    }

    let content_len: usize = headers
        .get("content-length")
        .and_then(|s| s.parse().ok())
        .unwrap_or(0);
    let mut body_bytes = initial_body.as_bytes().to_vec();
    while body_bytes.len() < content_len {
        let mut more = vec![0u8; (content_len - body_bytes.len()).min(8192)];
        match stream.read(&mut more) {
            Ok(0) | Err(_) => break,
            Ok(k) => body_bytes.extend_from_slice(&more[..k]),
        }
    }
    body_bytes.truncate(content_len);
    let body_str = String::from_utf8_lossy(&body_bytes).into_owned();

    if method == "GET" && path == "/health" {
        write_http_json(&mut stream, "200 OK", &json!({"ok": true}));
        return;
    }

    if method == "GET" && path.starts_with("/jobs/") {
        let job_id = path.trim_start_matches("/jobs/");
        let status_json = match jobs.lock() {
            Ok(guard) => match guard.get(job_id) {
                Some(JobStatus::Running) => json!({"job_id": job_id, "status": "running"}),
                Some(JobStatus::Done(res)) => {
                    json!({"job_id": job_id, "status": "done", "result": res})
                }
                Some(JobStatus::Error(err)) => {
                    json!({"job_id": job_id, "status": "error", "error": err})
                }
                None => {
                    write_http_json(
                        &mut stream,
                        "404 Not Found",
                        &json!({"error": "job not found"}),
                    );
                    return;
                }
            },
            Err(_) => json!({"error": "lock poisoned"}),
        };
        write_http_json(&mut stream, "200 OK", &status_json);
        return;
    }

    let user_id = sanitize_user_id(
        headers
            .get("x-user-id")
            .map(String::as_str)
            .unwrap_or("default"),
    );
    let user_dir = workspace_root.join(&user_id);
    let _ = std::fs::create_dir_all(&user_dir);

    if method == "POST" && path == "/jobs/export" {
        let job_id = format!(
            "job_{}_{}",
            user_id,
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(0, |d| d.as_millis())
        );
        if let Ok(mut guard) = jobs.lock() {
            guard.insert(job_id.clone(), JobStatus::Running);
        }
        let jobs_bg = Arc::clone(jobs);
        let jid = job_id.clone();
        let payload = body_str;
        thread::spawn(move || {
            let mut srv = McpServer::new();
            let status = match srv.handle_line(&payload) {
                Some(res) => JobStatus::Done(res),
                None => JobStatus::Error("empty or invalid request".to_owned()),
            };
            if let Ok(mut guard) = jobs_bg.lock() {
                guard.insert(jid, status);
            }
        });
        write_http_json(
            &mut stream,
            "202 Accepted",
            &json!({"job_id": job_id, "status": "running"}),
        );
        return;
    }

    if method == "POST" && (path == "/mcp" || path == "/") {
        let resp = match servers.lock() {
            Ok(mut guard) => {
                let srv = guard.entry(user_id).or_insert_with(McpServer::new);
                srv.handle_line(&body_str)
            }
            Err(_) => None,
        };
        match resp {
            Some(r) => {
                let v: Value = serde_json::from_str(&r).unwrap_or_else(|_| json!({"raw": r}));
                write_http_json(&mut stream, "200 OK", &v);
            }
            None => write_http_json(&mut stream, "202 Accepted", &json!({"ok": true})),
        }
        return;
    }

    write_http_json(&mut stream, "404 Not Found", &json!({"error": "not found"}));
}

fn sanitize_user_id(raw: &str) -> String {
    let cleaned: String = raw
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_')
        .collect();
    if cleaned.is_empty() {
        "default".to_owned()
    } else {
        cleaned
    }
}

fn write_http_json(stream: &mut TcpStream, status: &str, body: &Value) {
    let json_str = serde_json::to_string(body).unwrap_or_else(|_| "{}".to_owned());
    let resp = format!(
        "HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{json_str}",
        json_str.len()
    );
    let _ = stream.write_all(resp.as_bytes());
    let _ = stream.flush();
}
