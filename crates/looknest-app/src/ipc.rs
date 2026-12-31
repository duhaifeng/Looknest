use std::io::{BufRead, BufReader, Write};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver};
use std::thread;
use std::time::Duration;

pub fn socket_path() -> PathBuf {
    let user = std::env::var("USER").unwrap_or_else(|_| "user".to_string());
    std::env::temp_dir().join(format!("looknest-{user}.sock"))
}

pub fn try_send_to_running(path: &Path) -> bool {
    let socket = socket_path();
    let Ok(mut stream) = UnixStream::connect(&socket) else {
        return false;
    };
    let _ = stream.set_write_timeout(Some(Duration::from_millis(400)));
    writeln!(stream, "{}", path.display()).is_ok()
}

pub fn start_server() -> std::io::Result<Receiver<PathBuf>> {
    let socket = socket_path();
    if socket.exists() {
        let _ = std::fs::remove_file(&socket);
    }
    let listener = UnixListener::bind(&socket)?;
    listener.set_nonblocking(true)?;
    let (tx, rx) = mpsc::channel();
    thread::spawn(move || {
        loop {
            match listener.accept() {
                Ok((stream, _)) => {
                    let _ = stream.set_nonblocking(false);
                    let mut reader = BufReader::new(stream);
                    let mut line = String::new();
                    if reader.read_line(&mut line).is_ok() {
                        let path = PathBuf::from(line.trim());
                        if !path.as_os_str().is_empty() {
                            let _ = tx.send(path);
                        }
                    }
                }
                Err(err) if err.kind() == std::io::ErrorKind::WouldBlock => {
                    thread::sleep(Duration::from_millis(80));
                }
                Err(_) => thread::sleep(Duration::from_millis(200)),
            }
        }
    });
    Ok(rx)
}
