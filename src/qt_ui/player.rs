use anyhow::Result;
use std::{
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    thread,
    time::Duration,
};
/// Loopback origin for the original visible official player.
pub struct PlayerHost {
    port: u16,
    stop: Arc<AtomicBool>,
    worker: Option<thread::JoinHandle<()>>,
}
impl PlayerHost {
    pub fn new() -> Result<Self> {
        let server = tiny_http::Server::http("127.0.0.1:0").map_err(|e| anyhow::anyhow!("{e}"))?;
        let port = server.server_addr().to_ip().unwrap().port();
        let stop = Arc::new(AtomicBool::new(false));
        let flag = stop.clone();
        let worker = thread::spawn(move || {
            while !flag.load(Ordering::Relaxed) {
                let Ok(Some(request)) = server.recv_timeout(Duration::from_millis(100)) else {
                    continue;
                };
                let page = page(request.url());
                let mut response =
                    tiny_http::Response::from_string(page.clone().unwrap_or_default())
                        .with_status_code(if page.is_some() { 200 } else { 404 });
                for (k, v) in [
                    ("Content-Type", "text/html; charset=utf-8"),
                    ("Referrer-Policy", "strict-origin-when-cross-origin"),
                    ("Cache-Control", "no-store"),
                ] {
                    response.add_header(tiny_http::Header::from_bytes(k, v).unwrap());
                }
                let _ = request.respond(response);
            }
        });
        Ok(Self {
            port,
            stop,
            worker: Some(worker),
        })
    }
    pub fn url(&self, video: &str, start: u64, end: u64) -> Result<String> {
        anyhow::ensure!(crate::model::valid_video(video), "올바르지 않은 재생 주소");
        Ok(format!(
            "http://127.0.0.1:{}/player/{video}?start={}&end={}",
            self.port,
            start.min(86400),
            end.min(86400)
        ))
    }
}
impl Drop for PlayerHost {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}
fn page(url: &str) -> Option<String> {
    let (path, query) = url.split_once('?').unwrap_or((url, ""));
    let video = path.strip_prefix("/player/")?;
    if !crate::model::valid_video(video) {
        return None;
    }
    let (mut start, mut end) = (0, 0);
    for pair in query.split('&').filter(|s| !s.is_empty()) {
        let (k, v) = pair.split_once('=')?;
        let n = v.parse::<u64>().ok()?.min(86400);
        match k {
            "start" => start = n,
            "end" => end = n,
            _ => return None,
        }
    }
    Some(
        include_str!("../../ui/library-player.html")
            .replace("VIDEO_ID", &serde_json::to_string(video).ok()?)
            .replace("START", &start.to_string())
            .replace("END", &end.to_string()),
    )
}
#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};
    #[test]
    fn official_player_uses_loopback_and_segment_bounds() {
        let host = PlayerHost::new().unwrap();
        let url = host.url("dQw4w9WgXcQ", 20, 50).unwrap();
        let mut socket = std::net::TcpStream::connect(("127.0.0.1", host.port)).unwrap();
        write!(
            socket,
            "GET {} HTTP/1.0\r\nHost: localhost\r\n\r\n",
            url.split_once(&host.port.to_string()).unwrap().1
        )
        .unwrap();
        let mut response = String::new();
        socket.read_to_string(&mut response).unwrap();
        assert!(response.contains("200 OK"));
        assert!(response.contains("start=20,end=50"));
        assert!(response.contains("youtube.com/iframe_api"));
        assert!(!response.contains("VIDEO_ID"));
    }
    #[test]
    fn malformed_player_routes_are_rejected() {
        for route in [
            "/etc/passwd",
            "/player/../bad",
            "/player/dQw4w9WgXcQ?start=-1",
            "/player/dQw4w9WgXcQ?end=bad",
        ] {
            assert!(page(route).is_none(), "{route}");
        }
    }
}
