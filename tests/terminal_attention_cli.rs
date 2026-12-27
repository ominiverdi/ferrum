use std::{
    fs::File,
    io::{Read, Write},
    os::{fd::FromRawFd, unix::process::CommandExt},
    path::Path,
    process::{Child, Command, ExitStatus, Stdio},
    thread,
    time::{Duration, Instant},
};

const NORMAL_TITLE: &str = "Ferrum: Demo";
const STARRED_TITLE: &str = "* Ferrum: Demo";
const NORMAL_SEQUENCE: &[u8] = b"\x1b]0;Ferrum: Demo\x07";
const STARRED_SEQUENCE: &[u8] = b"\x1b]0;* Ferrum: Demo\x07";

struct PtyChild {
    child: Child,
    master: File,
}

impl PtyChild {
    fn spawn(root: &Path) -> Self {
        for directory in ["config", "data", "home"] {
            std::fs::create_dir_all(root.join(directory)).unwrap();
        }
        let mut master = -1;
        let mut slave = -1;
        let size = libc::winsize {
            ws_row: 24,
            ws_col: 80,
            ws_xpixel: 0,
            ws_ypixel: 0,
        };
        // SAFETY: the pointers refer to valid local integers and a valid winsize;
        // null name/termios pointers request the system defaults.
        let opened = unsafe {
            libc::openpty(
                &mut master,
                &mut slave,
                std::ptr::null_mut(),
                std::ptr::null(),
                &size,
            )
        };
        assert_eq!(
            opened,
            0,
            "openpty failed: {}",
            std::io::Error::last_os_error()
        );
        // SAFETY: fcntl operates on the new master descriptor and does not retain pointers.
        let flags = unsafe { libc::fcntl(master, libc::F_GETFL) };
        assert!(
            flags >= 0,
            "F_GETFL failed: {}",
            std::io::Error::last_os_error()
        );
        // SAFETY: as above, with a valid flags value returned by F_GETFL.
        let changed = unsafe { libc::fcntl(master, libc::F_SETFL, flags | libc::O_NONBLOCK) };
        assert!(
            changed >= 0,
            "F_SETFL failed: {}",
            std::io::Error::last_os_error()
        );

        let mut command = Command::new(env!("CARGO_BIN_EXE_ferrum"));
        command
            .args(["--title", "Demo", "--no-tools"])
            .current_dir(root)
            .env("FERRUM_CONFIG_DIR", root.join("config"))
            .env("FERRUM_DATA_DIR", root.join("data"))
            .env("FERRUM_OFFLINE", "1")
            .env("HOME", root.join("home"))
            .env("TERM", "xterm-256color")
            .env("NO_COLOR", "1")
            .env_remove("TMUX")
            .env_remove("VTE_VERSION")
            .env_remove("GNOME_TERMINAL_SCREEN")
            .env_remove("FERRUM_TERMINAL_FOCUS")
            .env_remove("FERRUM_FAKE_SCRIPT");
        // SAFETY: each duplicated descriptor is owned by exactly one Stdio value.
        unsafe {
            command
                .stdin(Stdio::from(File::from_raw_fd(libc::dup(slave))))
                .stdout(Stdio::from(File::from_raw_fd(libc::dup(slave))))
                .stderr(Stdio::from(File::from_raw_fd(libc::dup(slave))))
                .pre_exec(|| {
                    // Make the PTY the controlling terminal before exec. Stdout/stdin
                    // have already been mapped to the slave by Command.
                    if libc::setsid() == -1 {
                        return Err(std::io::Error::last_os_error());
                    }
                    if libc::ioctl(0, libc::TIOCSCTTY, 0) == -1 {
                        return Err(std::io::Error::last_os_error());
                    }
                    Ok(())
                });
        }
        let child = command.spawn().unwrap();
        // SAFETY: the parent no longer needs its original slave descriptor; the
        // child owns the duplicated descriptors installed above.
        unsafe {
            libc::close(slave);
        }
        // SAFETY: the parent retains sole ownership of the master descriptor.
        let master = unsafe { File::from_raw_fd(master) };
        Self { child, master }
    }

    fn send(&mut self, data: &[u8]) {
        self.master.write_all(data).unwrap();
        self.master.flush().unwrap();
    }

    fn pump(&mut self, output: &mut Vec<u8>, duration: Duration) {
        let deadline = Instant::now() + duration;
        let mut buffer = [0u8; 4096];
        while Instant::now() < deadline {
            match self.master.read(&mut buffer) {
                Ok(0) => break,
                Ok(count) => output.extend_from_slice(&buffer[..count]),
                Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                    thread::sleep(Duration::from_millis(10));
                }
                Err(error) if error.kind() == std::io::ErrorKind::Interrupted => {}
                Err(error) if error.raw_os_error() == Some(libc::EIO) => break,
                Err(error) => panic!("PTY read failed: {error}"),
            }
        }
    }

    fn wait_for(&mut self, output: &mut Vec<u8>, needle: &[u8], start: usize, timeout: Duration) {
        let deadline = Instant::now() + timeout;
        while !contains(&output[start..], needle) {
            assert!(
                Instant::now() < deadline,
                "timed out waiting for {needle:?}"
            );
            self.pump(output, Duration::from_millis(50));
        }
    }

    fn wait_for_exit(&mut self, output: &mut Vec<u8>) -> ExitStatus {
        let deadline = Instant::now() + Duration::from_secs(5);
        loop {
            if let Some(status) = self.child.try_wait().unwrap() {
                return status;
            }
            assert!(Instant::now() < deadline, "Ferrum did not exit after /quit");
            self.pump(output, Duration::from_millis(50));
        }
    }
}

impl Drop for PtyChild {
    fn drop(&mut self) {
        if matches!(self.child.try_wait(), Ok(None)) {
            // SAFETY: setsid made the child a process-group leader. Signal only
            // that test-specific group, then reap the direct child.
            unsafe {
                libc::kill(-(self.child.id() as i32), libc::SIGTERM);
            }
            let _ = self.child.wait();
        }
    }
}

fn contains(haystack: &[u8], needle: &[u8]) -> bool {
    !needle.is_empty()
        && haystack
            .windows(needle.len())
            .any(|window| window == needle)
}

fn titles(output: &[u8]) -> Vec<String> {
    String::from_utf8_lossy(output)
        .split("\x1b]0;")
        .skip(1)
        .filter_map(|rest| rest.split('\x07').next())
        .map(str::to_string)
        .collect()
}

#[test]
fn real_interactive_binary_clears_completion_star_on_text_insert() {
    let root = tempfile::tempdir().unwrap();
    let mut child = PtyChild::spawn(root.path());
    let mut output = Vec::new();
    child.wait_for(&mut output, b"ferrum> ", 0, Duration::from_secs(10));

    // Every completed interactive turn sets the star, even while focused.
    let mark = output.len();
    child.send(b"hello\r");
    child.wait_for(&mut output, STARRED_SEQUENCE, mark, Duration::from_secs(8));
    child.wait_for(&mut output, b"ferrum> ", mark, Duration::from_secs(8));
    assert!(
        titles(&output[mark..])
            .iter()
            .any(|title| title == STARRED_TITLE)
    );

    // Navigation and deletion keys do not clear the star.
    let mark = output.len();
    child.send(b"\x1b[D");
    child.send(b"\x7f");
    child.pump(&mut output, Duration::from_millis(200));
    assert!(
        !contains(&output[mark..], NORMAL_SEQUENCE),
        "{}",
        String::from_utf8_lossy(&output[mark..])
    );

    // The first inserted character clears it before Enter is pressed.
    let mark = output.len();
    child.send(b"x");
    child.wait_for(&mut output, NORMAL_SEQUENCE, mark, Duration::from_secs(5));
    assert!(
        titles(&output[mark..])
            .iter()
            .any(|title| title == NORMAL_TITLE)
    );
    child.send(b"\x7f");

    // A bracketed paste clears a star from a later turn as well.
    let mark = output.len();
    child.send(b"hello\r");
    child.wait_for(&mut output, STARRED_SEQUENCE, mark, Duration::from_secs(8));
    child.wait_for(&mut output, b"ferrum> ", mark, Duration::from_secs(8));
    let mark = output.len();
    child.send(b"\x1b[200~y\x1b[201~");
    child.wait_for(&mut output, NORMAL_SEQUENCE, mark, Duration::from_secs(5));

    child.send(b"\x7f");
    child.send(b"/quit\r");
    let status = child.wait_for_exit(&mut output);
    assert!(status.success(), "{}", String::from_utf8_lossy(&output));
}
