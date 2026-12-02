//! Terminal mode helpers.

/// Keep kernel newline translation (`OPOST | ONLCR`) enabled while crossterm raw
/// mode is active.
///
/// `crossterm::terminal::enable_raw_mode` clears `OPOST`, which stops the kernel
/// from translating a bare `\n` into `\r\n`. Terminals that defer wrapping keep
/// the cursor parked at the last column after a full-width line, so a following
/// bare `\n` moves down without returning to column 0 and the next line starts
/// mid-row. Restoring `OPOST | ONLCR` after entering raw mode keeps output lines
/// left-aligned while raw input handling remains in effect. Text that already
/// writes `\r\n` becomes `\r\r\n`, which renders the same (return, return, feed).
///
/// This must be called after `enable_raw_mode`, because enabling raw mode resets
/// the output flags.
pub fn keep_newline_translation() {
    // The line discipline is a property of the controlling terminal, shared by the
    // standard streams that point at it. Apply to each fd so the effect holds
    // regardless of which stream raw mode was queried through.
    for fd in [0i32, 1, 2] {
        enable_newline_translation_on_fd(fd);
    }
}

/// Restore `OPOST | ONLCR` on one descriptor. Non-terminal descriptors are
/// ignored. Exposed for tests that drive a pseudo-terminal directly.
#[cfg(unix)]
pub(crate) fn enable_newline_translation_on_fd(fd: i32) {
    // SAFETY: `tcgetattr` and `tcsetattr` operate on `fd`. A zeroed `termios` is a
    // valid structure and is fully populated by a successful `tcgetattr`; errors
    // (for example a non-terminal descriptor) are ignored.
    unsafe {
        let mut termios: libc::termios = std::mem::zeroed();
        if libc::tcgetattr(fd, &mut termios) != 0 {
            return;
        }
        termios.c_oflag |= (libc::OPOST | libc::ONLCR) as libc::tcflag_t;
        libc::tcsetattr(fd, libc::TCSANOW, &termios);
    }
}

#[cfg(all(test, unix))]
mod tests {
    use super::enable_newline_translation_on_fd;

    #[test]
    fn restores_newline_translation_after_raw_mode_clears_it() {
        let mut master = 0i32;
        let mut slave = 0i32;
        // SAFETY: null name/termios/winsize asks openpty to use defaults; the two
        // descriptor pointers are valid and live for the call.
        let opened = unsafe {
            libc::openpty(
                &mut master,
                &mut slave,
                std::ptr::null_mut(),
                std::ptr::null(),
                std::ptr::null(),
            )
        };
        if opened != 0 {
            // A pty may be unavailable in a sandboxed runner; nothing to assert.
            return;
        }

        // SAFETY: descriptors were just opened by openpty.
        unsafe {
            // Simulate crossterm enable_raw_mode clearing OPOST on the slave.
            let mut termios: libc::termios = std::mem::zeroed();
            assert_eq!(libc::tcgetattr(slave, &mut termios), 0);
            termios.c_oflag &= !(libc::OPOST | libc::ONLCR) as libc::tcflag_t;
            assert_eq!(libc::tcsetattr(slave, libc::TCSANOW, &termios), 0);

            enable_newline_translation_on_fd(slave);

            let mut after: libc::termios = std::mem::zeroed();
            assert_eq!(libc::tcgetattr(slave, &mut after), 0);
            assert_ne!(after.c_oflag & libc::OPOST as libc::tcflag_t, 0);
            assert_ne!(after.c_oflag & libc::ONLCR as libc::tcflag_t, 0);

            libc::close(master);
            libc::close(slave);
        }
    }

    #[test]
    fn non_terminal_descriptor_is_ignored() {
        // Reading termios on a non-terminal fails; the helper must not panic.
        enable_newline_translation_on_fd(-1);
    }
}
