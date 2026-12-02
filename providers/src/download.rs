//! Bounded GET for the plugin index and plugin assets (Phase 14.E, ADR 0024).
//!
//! This is the only place the plugin commands touch the network. It returns bytes and nothing
//! else: the caller checks the hash, opens the archive and asks the user. A body larger than
//! `max_bytes` is an error, not a truncated success.

use std::io::Read;
use std::time::Duration;

pub fn fetch_limited(url: &str, max_bytes: usize) -> Result<Vec<u8>, String> {
    fetch_with_timeout(url, max_bytes, Duration::from_mins(1))
}

/// [`fetch_limited`] with a caller-chosen total timeout.
pub fn fetch_with_timeout(
    url: &str,
    max_bytes: usize,
    timeout: Duration,
) -> Result<Vec<u8>, String> {
    let agent = ureq::AgentBuilder::new().timeout(timeout).build();
    let response = agent
        .get(url)
        .set("User-Agent", "Universal-Minecraft-Mod-Porter")
        .call()
        .map_err(|e| format!("download of {url} failed: {e}"))?;
    let mut body = Vec::new();
    response
        .into_reader()
        .take(max_bytes as u64 + 1)
        .read_to_end(&mut body)
        .map_err(|e| format!("could not read {url}: {e}"))?;
    if body.len() > max_bytes {
        return Err(format!("{url} is larger than {max_bytes} bytes"));
    }
    Ok(body)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{BufRead, BufReader, Write};
    use std::net::TcpListener;

    fn serve_once(body: Vec<u8>) -> String {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let mut reader = BufReader::new(stream.try_clone().unwrap());
            let mut line = String::new();
            while reader.read_line(&mut line).unwrap() > 0 && line != "\r\n" {
                line.clear();
            }
            let head = format!(
                "HTTP/1.1 200 OK\r\ncontent-length: {}\r\nconnection: close\r\n\r\n",
                body.len()
            );
            stream.write_all(head.as_bytes()).unwrap();
            stream.write_all(&body).unwrap();
        });
        format!("http://{address}/asset")
    }

    #[test]
    fn returns_the_body_and_refuses_one_over_the_limit() {
        let url = serve_once(b"hello".to_vec());
        assert_eq!(fetch_limited(&url, 5).unwrap(), b"hello");
        let url = serve_once(b"hello!".to_vec());
        assert!(fetch_limited(&url, 5).unwrap_err().contains("larger than"));
        assert!(fetch_limited("http://127.0.0.1:1/x", 5).is_err());
    }

    #[test]
    fn a_silent_server_times_out() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/x", listener.local_addr().unwrap());
        // Accept and never answer, like a network that drops traffic.
        std::thread::spawn(move || {
            let _held = listener.accept();
            std::thread::sleep(Duration::from_secs(30));
        });
        let start = std::time::Instant::now();
        assert!(fetch_with_timeout(&url, 5, Duration::from_secs(1)).is_err());
        assert!(start.elapsed() < Duration::from_secs(5));
    }
}
