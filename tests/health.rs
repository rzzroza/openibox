use openibox::health::{HealthClient, UpstreamStatus};
use std::io::{Read, Write};
use std::net::TcpListener;
use std::sync::{Arc, Mutex};

fn serve(responses: Vec<(u16, &'static str)>) -> (String, Arc<Mutex<Vec<String>>>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    let paths = Arc::new(Mutex::new(Vec::new()));
    let paths_clone = paths.clone();
    std::thread::spawn(move || {
        for (status, body) in responses {
            let Ok((mut stream, _)) = listener.accept() else {
                return;
            };
            let mut buf = [0u8; 2048];
            let n = stream.read(&mut buf).unwrap_or(0);
            let req = String::from_utf8_lossy(&buf[..n]).to_string();
            if let Some(line) = req.lines().next() {
                if let Some(path) = line.split_whitespace().nth(1) {
                    paths_clone.lock().unwrap().push(path.to_string());
                }
            }
            let reason = if status == 200 { "OK" } else { "ERR" };
            let resp = format!(
                "HTTP/1.1 {} {}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                status,
                reason,
                body.len(),
                body
            );
            let _ = stream.write_all(resp.as_bytes());
            let _ = stream.flush();
        }
    });
    (format!("http://{}", addr), paths)
}

#[test]
fn tunnel_health_cases() {
    let hc = HealthClient::new();
    assert!(!hc.tunnel_healthy(""));
    let (url, paths) = serve(vec![(200, r#"{"ok":true}"#), (503, "down")]);
    assert!(hc.tunnel_healthy(&url));
    assert!(!hc.tunnel_healthy(&url));
    assert_eq!(paths.lock().unwrap()[0], "/api/health");
    assert!(!hc.tunnel_healthy("http://127.0.0.1:1"));
}

#[test]
fn upstream_health_cases() {
    let hc = HealthClient::new();
    assert!(!hc.upstream_healthy(""));
    let (url, paths) = serve(vec![
        (200, r#"{"data":[{"id":"m"}]}"#),
        (401, "unauthorized"),
        (404, "nope"),
        (200, "hello"),
    ]);
    assert!(hc.upstream_healthy(&url));
    assert!(hc.upstream_healthy(&url));
    assert!(!hc.upstream_healthy(&url));
    assert!(!hc.upstream_healthy(&url));
    assert_eq!(paths.lock().unwrap()[0], "/v1/models");
}

#[test]
fn upstream_status_detects_limit() {
    let hc = HealthClient::new();
    let (url, _) = serve(vec![
        (429, "rate limited"),
        (402, "payment required"),
        (429, "rate limited"),
    ]);
    assert_eq!(hc.upstream_status(&url), UpstreamStatus::Limit);
    assert!(!hc.upstream_healthy(&url));
    assert_eq!(hc.upstream_status(&url), UpstreamStatus::Limit);
    let (url, _) = serve(vec![(200, r#"{"error":"quota exceeded"}"#)]);
    assert_eq!(hc.upstream_status(&url), UpstreamStatus::Limit);
    let (url, _) = serve(vec![(500, "down")]);
    assert_eq!(hc.upstream_status(&url), UpstreamStatus::Down);
}

#[test]
fn keep_alive_and_fully_healthy() {
    let hc = HealthClient::new();
    let (url, _) = serve(vec![(200, "ok")]);
    assert!(hc.keep_alive(&url));

    let (url, _) = serve(vec![(500, "err")]);
    assert!(!hc.keep_alive(&url));

    let (url, paths) = serve(vec![(200, "ok"), (200, r#"{"data":[]}"#)]);
    assert!(hc.is_fully_healthy(&url));
    let p = paths.lock().unwrap().clone();
    assert_eq!(p, vec!["/api/health", "/v1/models"]);

    let (url, _) = serve(vec![(200, "ok"), (500, "down")]);
    assert!(!hc.is_fully_healthy(&url));
}
