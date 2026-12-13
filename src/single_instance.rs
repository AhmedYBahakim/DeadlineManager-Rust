use std::env;
use std::fs;
use std::io::{Read, Write};
use std::net::{Ipv4Addr, SocketAddrV4, TcpListener, TcpStream};
use std::path::PathBuf;
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc,
};
use std::thread;
use std::time::{Duration, Instant};

pub fn server_name() -> String {
    let user = env::var("USERNAME")
        .or_else(|_| env::var("USER"))
        .unwrap_or_else(|_| "user".to_string());
    let session = env::var("SESSIONNAME").unwrap_or_default();
    let raw = format!("DeadlineManager-{}-{}", user, session);
    raw.chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.') {
                c
            } else {
                '_'
            }
        })
        .collect()
}

fn lock_file_path(name: &str) -> PathBuf {
    env::temp_dir().join(format!("{}.port", name))
}

/// Returns `true` if a running Qt/Python instance accepted a `show` command over its Windows named pipe.
#[cfg(target_os = "windows")]
fn try_notify_named_pipe(name: &str) -> bool {
    let pipe_path = format!(r"\\.\pipe\{}", name);
    if let Ok(mut file) = fs::OpenOptions::new().write(true).open(&pipe_path) {
        let _ = file.write_all(b"show");
        let _ = file.flush();
        return true;
    }
    false
}

#[cfg(not(target_os = "windows"))]
fn try_notify_named_pipe(_name: &str) -> bool {
    false
}

fn try_notify_tcp(name: &str) -> bool {
    let path = lock_file_path(name);
    let Ok(contents) = fs::read_to_string(&path) else {
        return false;
    };
    let Ok(port) = contents.trim().parse::<u16>() else {
        return false;
    };
    let addr = SocketAddrV4::new(Ipv4Addr::LOCALHOST, port);
    let Ok(mut stream) = TcpStream::connect_timeout(&addr.into(), Duration::from_millis(200))
    else {
        return false;
    };
    let _ = stream.set_write_timeout(Some(Duration::from_millis(200)));
    let _ = stream.set_read_timeout(Some(Duration::from_millis(200)));
    if stream.write_all(b"DeadlineManager:show").is_err() {
        return false;
    }
    let _ = stream.flush();
    let mut ack = [0u8; 2];
    stream.read_exact(&mut ack).is_ok() && &ack == b"ok"
}

pub struct SingleInstance {
    name: String,
    is_primary: bool,
    show_requested: Arc<AtomicBool>,
    stop_flag: Arc<AtomicBool>,
    port: Option<u16>,
}

impl SingleInstance {
    pub fn new(custom_name: Option<String>) -> Self {
        Self {
            name: custom_name.unwrap_or_else(server_name),
            is_primary: false,
            show_requested: Arc::new(AtomicBool::new(false)),
            stop_flag: Arc::new(AtomicBool::new(false)),
            port: None,
        }
    }

    pub fn show_flag(&self) -> Arc<AtomicBool> {
        Arc::clone(&self.show_requested)
    }

    #[allow(dead_code)]
    pub fn is_primary(&self) -> bool {
        self.is_primary
    }

    pub fn acquire(&mut self, wait_seconds: f64) -> bool {
        let deadline = Instant::now() + Duration::from_secs_f64(wait_seconds.max(0.0));
        loop {
            if try_notify_tcp(&self.name) || try_notify_named_pipe(&self.name) {
                self.is_primary = false;
                return false;
            }

            if let Ok(listener) =
                TcpListener::bind(SocketAddrV4::new(Ipv4Addr::LOCALHOST, 0))
            {
                if let Ok(local_addr) = listener.local_addr() {
                    let port = local_addr.port();
                    let lock_path = lock_file_path(&self.name);
                    if fs::write(&lock_path, port.to_string()).is_ok() {
                        let _ = listener.set_nonblocking(true);
                        self.port = Some(port);
                        self.is_primary = true;
                        let show_flag = Arc::clone(&self.show_requested);
                        let stop_flag = Arc::clone(&self.stop_flag);
                        let _ = thread::Builder::new()
                            .name("deadline-single-instance".to_string())
                            .spawn(move || {
                                while !stop_flag.load(Ordering::Relaxed) {
                                    match listener.accept() {
                                        Ok((mut stream, _)) => {
                                            let _ = stream.set_read_timeout(Some(
                                                Duration::from_millis(200),
                                            ));
                                            let mut buf = [0u8; 64];
                                            if let Ok(n) = stream.read(&mut buf) {
                                                if buf[..n]
                                                    .starts_with(b"DeadlineManager:show")
                                                {
                                                    let _ = stream.write_all(b"ok");
                                                    let _ = stream.flush();
                                                    show_flag.store(true, Ordering::SeqCst);
                                                }
                                            }
                                        }
                                        Err(ref e)
                                            if e.kind() == std::io::ErrorKind::WouldBlock =>
                                        {
                                            thread::sleep(Duration::from_millis(60));
                                        }
                                        Err(_) => {
                                            thread::sleep(Duration::from_millis(100));
                                        }
                                    }
                                }
                            });
                        return true;
                    }
                }
            }

            if Instant::now() >= deadline {
                break;
            }
            thread::sleep(Duration::from_millis(50));
        }

        true
    }

    pub fn close(&mut self) {
        self.stop_flag.store(true, Ordering::SeqCst);
        if self.is_primary {
            let path = lock_file_path(&self.name);
            if let (Some(port), Ok(contents)) = (self.port, fs::read_to_string(&path)) {
                if contents.trim().parse::<u16>().ok() == Some(port) {
                    let _ = fs::remove_file(&path);
                }
            }
            self.is_primary = false;
        }
    }
}

impl Drop for SingleInstance {
    fn drop(&mut self) {
        self.close();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_server_name_is_valid() {
        let name = server_name();
        assert!(name.starts_with("DeadlineManager-"));
        assert!(name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.')));
    }

    #[test]
    fn test_second_instance_notifies_primary() {
        let name = format!(
            "DeadlineManager-rust-test-{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        );
        let mut primary = SingleInstance::new(Some(name.clone()));
        let mut secondary = SingleInstance::new(Some(name));

        assert!(primary.acquire(1.0));
        assert!(primary.is_primary());

        assert!(!secondary.acquire(1.0));
        assert!(!secondary.is_primary());

        let flag = primary.show_flag();
        let mut notified = false;
        for _ in 0..40 {
            if flag.load(Ordering::SeqCst) {
                notified = true;
                break;
            }
            thread::sleep(Duration::from_millis(15));
        }
        assert!(notified);
        primary.close();
    }
}
