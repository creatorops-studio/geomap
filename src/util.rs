//! Shared limits, escaping, and output-path guards.
//!
//! Caps are the first line of defence against resource exhaustion:
//! every user-controlled size (input file, canvas, GeoJSON text) is
//! bounded before any allocation happens.

use std::io::Write;
use std::os::unix::io::FromRawFd;
use std::path::{Component, Path};

/// Largest GeoJSON input file we will read (10 MiB).
pub const MAX_INPUT_BYTES: u64 = 10 * 1024 * 1024;
/// Largest canvas dimension (width or height, pixels).
pub const MAX_DIMENSION: u32 = 4096;
/// Smallest canvas dimension.
pub const MIN_DIMENSION: u32 = 16;
/// MCP stdin line cap (bytes).
pub const MCP_MAX_LINE: usize = 1024 * 1024;
/// MCP PNG base64 cap (encoded bytes).
pub const MCP_MAX_PNG_B64: usize = 8 * 1024 * 1024;
/// MCP SVG text cap (bytes).
pub const MCP_MAX_SVG: usize = 8 * 1024 * 1024;

/// Escape a string for safe terminal / log output: strip control
/// characters, ANSI escapes, bidi overrides and zero-width /
/// separator characters. JSON output is handled by serde_json and
/// needs no extra escaping.
///
/// The Cf (format) ranges are listed explicitly: bidi controls and
/// isolates (200B–200F, 202A–202E, 2060–206F), soft hyphen (00AD),
/// Arabic letter mark (061C), Mongolian vowel separator (180E),
/// combining grapheme joiner (034F), interlinear annotation anchors
/// (FFF9–FFFB), tag characters (E0001, E0020–E007F) and the byte
/// order mark (FEFF).
pub fn esc(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        let cp = c as u32;
        let is_cf = cp == 0x00ad
            || cp == 0x034f
            || cp == 0x061c
            || cp == 0x180e
            || (0x200b..=0x200f).contains(&cp)
            || (0x202a..=0x202e).contains(&cp)
            || (0x2060..=0x206f).contains(&cp)
            || cp == 0xfeff
            || (0xfff9..=0xfffb).contains(&cp)
            || cp == 0xe0001
            || (0xe0020..=0xe007f).contains(&cp);
        let is_zl_zp = cp == 0x2028 || cp == 0x2029;
        if c.is_control() || c == '\u{7f}' || is_cf || is_zl_zp {
            out.push_str(&format!("\\u{{{:x}}}", cp));
        } else {
            out.push(c);
        }
    }
    out
}

/// Escape a string for inclusion in XML text/attribute content.
/// Also strips XML 1.0-illegal control characters (they cannot
/// appear in a well-formed document at all).
pub fn xml_escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '&' => out.push_str("&amp;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            c if (c as u32) < 0x20 && c != '\t' && c != '\n' && c != '\r' => {
                // XML 1.0-illegal control character: drop it.
            }
            c if (c as u32) == 0x7f => {
                // DEL is legal in XML 1.0 but invisible; drop it.
            }
            c => out.push(c),
        }
    }
    out
}

/// Write bytes to stdout without panicking on a broken pipe
/// (e.g. `geomap ... | head -c 100`). Returns an io error
/// instead of exiting 101.
pub fn write_stdout(bytes: &[u8]) -> std::io::Result<()> {
    let mut out = std::io::stdout().lock();
    out.write_all(bytes)?;
    out.flush()
}

/// Read a file, capped at `MAX_INPUT_BYTES`. The cap is enforced on
/// the bytes actually read, not on `metadata().len()` (which is 0
/// for /dev/zero, procfs and pipes).
pub fn read_file_capped(path: &Path) -> Result<Vec<u8>, String> {
    use std::io::Read;
    let mut f = std::fs::File::open(path)
        .map_err(|e| format!("cannot read {}: {e}", esc(&path.display().to_string())))?;
    let mut buf = Vec::new();
    let mut chunk = [0u8; 8192];
    loop {
        let n = f
            .read(&mut chunk)
            .map_err(|e| format!("cannot read {}: {e}", esc(&path.display().to_string())))?;
        if n == 0 {
            break;
        }
        buf.extend_from_slice(&chunk[..n]);
        if buf.len() as u64 > MAX_INPUT_BYTES {
            return Err(format!(
                "file {} is larger than the {} MiB cap",
                esc(&path.display().to_string()),
                MAX_INPUT_BYTES / (1024 * 1024)
            ));
        }
    }
    Ok(buf)
}

/// True when two paths name the same file (by device+inode when both
/// exist, else by canonicalisation). A missing output is never the
/// same file as an existing input.
pub fn same_file(a: &Path, b: &Path) -> bool {
    use std::os::unix::fs::MetadataExt;
    let ma = std::fs::metadata(a);
    let mb = std::fs::metadata(b);
    match (ma, mb) {
        (Ok(x), Ok(y)) => x.dev() == y.dev() && x.ino() == y.ino(),
        _ => {
            let ca = a.canonicalize();
            let cb = b.canonicalize();
            matches!((ca, cb), (Ok(x), Ok(y)) if x == y)
        }
    }
}

/// The set of paths an output file must not clobber. Every command
/// that writes a file checks its output against its inputs.
pub fn check_output_path(output: &Path, inputs: &[&Path]) -> Result<(), String> {
    for input in inputs {
        if same_file(output, input) {
            return Err(format!(
                "refusing to overwrite input file {}",
                esc(&output.display().to_string())
            ));
        }
    }
    if output.is_symlink() {
        return Err(format!(
            "refusing to write through symlink {}",
            esc(&output.display().to_string())
        ));
    }
    Ok(())
}

/// Open the parent directory of `path` without following symlinks
/// (component-wise `openat(O_NOFOLLOW)`), then open `path` itself
/// inside it. Refuses when any parent component is a symlink, when
/// the leaf is a symlink, or when the leaf has more than one hard
/// link. Returns a `File` opened for writing (truncating).
/// On non-Unix targets this falls back to a leaf-only guard.
///
/// The hardlink check happens BEFORE any truncation: the leaf is
/// opened without `O_TRUNC`, `fstat`ed, and only then truncated
/// with `ftruncate`. Opening with `O_TRUNC` first and checking
/// afterwards would destroy the target of a hardlinked output
/// before refusing it.
pub fn open_output_file(path: &Path) -> Result<std::fs::File, String> {
    #[cfg(unix)]
    {
        use std::os::unix::ffi::OsStrExt;
        let parent = path.parent().unwrap_or_else(|| Path::new("."));
        let leaf = path
            .file_name()
            .ok_or_else(|| format!("no file name in {}", esc(&path.display().to_string())))?;
        let parent_fd = open_parent_nofollow(parent)?;
        let leaf_c = std::ffi::CString::new(leaf.as_bytes())
            .map_err(|_| "file name contains NUL".to_string())?;
        let fd = unsafe {
            libc::openat(
                parent_fd,
                leaf_c.as_ptr(),
                libc::O_WRONLY | libc::O_CREAT | libc::O_NOFOLLOW,
                0o666,
            )
        };
        if fd < 0 {
            let e = std::io::Error::last_os_error();
            unsafe { libc::close(parent_fd) };
            return Err(format!(
                "cannot open {}: {e}",
                esc(&path.display().to_string())
            ));
        }
        // Hardlink check BEFORE truncation.
        let mut st: libc::stat = unsafe { std::mem::zeroed() };
        let rc = unsafe { libc::fstat(fd, &mut st) };
        if rc != 0 {
            let e = std::io::Error::last_os_error();
            unsafe {
                libc::close(fd);
                libc::close(parent_fd);
            }
            return Err(format!(
                "cannot stat {}: {e}",
                esc(&path.display().to_string())
            ));
        }
        if st.st_nlink > 1 {
            unsafe {
                libc::close(fd);
                libc::close(parent_fd);
            }
            return Err(format!(
                "refusing to truncate hardlinked file {}",
                esc(&path.display().to_string())
            ));
        }
        let rc = unsafe { libc::ftruncate(fd, 0) };
        if rc != 0 {
            let e = std::io::Error::last_os_error();
            unsafe {
                libc::close(fd);
                libc::close(parent_fd);
            }
            return Err(format!(
                "cannot truncate {}: {e}",
                esc(&path.display().to_string())
            ));
        }
        unsafe { libc::close(parent_fd) };
        Ok(unsafe { std::fs::File::from_raw_fd(fd) })
    }
    #[cfg(not(unix))]
    {
        // Fallback: leaf-only guard (symlink + same-file checks).
        check_output_path(path, &[])?;
        std::fs::File::create(path)
            .map_err(|e| format!("cannot open {}: {e}", esc(&path.display().to_string())))
    }
}

#[cfg(unix)]
fn open_parent_nofollow(parent: &Path) -> Result<i32, String> {
    use std::os::unix::ffi::OsStrExt;
    // Walk the parent component by component from the root (or `.`),
    // opening each with O_NOFOLLOW so a symlinked component is
    // refused instead of followed.
    let mut fd = if parent.is_absolute() {
        unsafe { libc::open(c"/".as_ptr(), libc::O_RDONLY | libc::O_DIRECTORY) }
    } else {
        unsafe { libc::open(c".".as_ptr(), libc::O_RDONLY | libc::O_DIRECTORY) }
    };
    if fd < 0 {
        return Err(format!(
            "cannot open parent directory {}: {}",
            esc(&parent.display().to_string()),
            std::io::Error::last_os_error()
        ));
    }
    for comp in parent.components() {
        let name = match comp {
            Component::Normal(n) => n,
            Component::RootDir | Component::CurDir => continue,
            Component::ParentDir => {
                unsafe { libc::close(fd) };
                return Err("refusing a parent path containing '..'".to_string());
            }
            Component::Prefix(_) => {
                unsafe { libc::close(fd) };
                return Err("unsupported path prefix".to_string());
            }
        };
        let cname = std::ffi::CString::new(name.as_bytes())
            .map_err(|_| "path component contains NUL".to_string())?;
        let next = unsafe {
            libc::openat(
                fd,
                cname.as_ptr(),
                libc::O_RDONLY | libc::O_DIRECTORY | libc::O_NOFOLLOW,
            )
        };
        unsafe { libc::close(fd) };
        if next < 0 {
            return Err(format!(
                "cannot open parent directory {}: {}",
                esc(&parent.display().to_string()),
                std::io::Error::last_os_error()
            ));
        }
        fd = next;
    }
    Ok(fd)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn esc_strips_controls_and_bidi() {
        let s = esc("a\u{1b}[31mRED\u{202e}b\u{2066}c\u{0}d");
        assert!(!s.contains('\u{1b}'));
        assert!(!s.contains('\u{202e}'));
        assert!(!s.contains('\u{2066}'));
        assert!(s.contains("\\u{1b}"));
        assert!(s.contains("\\u{202e}"));
        assert!(s.contains("\\u{2066}"));
        assert!(s.contains("\\u{0}"));
        assert!(s.contains('a'));
    }

    #[test]
    fn xml_escape_escapes_and_drops_illegal() {
        assert_eq!(
            xml_escape("a<b>&\"'c\u{1}d\u{7f}e"),
            "a&lt;b&gt;&amp;&quot;&apos;cde"
        );
    }

    #[test]
    fn read_file_capped_rejects_dev_zero() {
        // /dev/zero has metadata len 0 but reads forever; the cap
        // must fire on bytes actually read.
        let r = read_file_capped(Path::new("/dev/zero"));
        assert!(r.is_err());
        assert!(r.unwrap_err().contains("larger than"));
    }

    #[test]
    fn same_file_detects_hardlink() {
        let dir = std::env::temp_dir().join("geomap-util-test");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let a = dir.join("a.txt");
        let b = dir.join("b.txt");
        std::fs::write(&a, b"hello").unwrap();
        std::fs::hard_link(&a, &b).unwrap();
        assert!(same_file(&a, &b));
        assert!(check_output_path(&b, &[&a]).is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
