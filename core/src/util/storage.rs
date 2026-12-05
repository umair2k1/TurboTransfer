use std::fs::File;
use std::path::Path;

/// Issues OS-level kernel readahead advisories to optimize sequential reading of large files into page cache.
///
/// On Linux/Android, issues `posix_fadvise(..., POSIX_FADV_SEQUENTIAL | POSIX_FADV_WILLNEED)` to trigger
/// asynchronous page-cache population ahead of chunk reader threads.
pub fn advise_sequential_read(file: &File, file_size: u64) {
    #[cfg(unix)]
    {
        use std::os::unix::io::AsRawFd;
        let fd = file.as_raw_fd();
        unsafe {
            libc::posix_fadvise(fd, 0, file_size as libc::off_t, libc::POSIX_FADV_SEQUENTIAL);
            libc::posix_fadvise(fd, 0, file_size as libc::off_t, libc::POSIX_FADV_WILLNEED);
        }
    }
    #[cfg(not(unix))]
    {
        let _ = (file, file_size);
    }
}

/// Opens a file for high-throughput sequential reading with platform-optimized kernel flags.
///
/// On Windows, sets `FILE_FLAG_SEQUENTIAL_SCAN` (0x08000000).
/// On Linux/Android, opens the file and applies `POSIX_FADV_SEQUENTIAL`.
pub fn open_sequential_read<P: AsRef<Path>>(path: P) -> std::io::Result<File> {
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        const FILE_FLAG_SEQUENTIAL_SCAN: u32 = 0x08000000;
        std::fs::OpenOptions::new()
            .read(true)
            .custom_flags(FILE_FLAG_SEQUENTIAL_SCAN)
            .open(path.as_ref())
    }
    #[cfg(unix)]
    {
        let file = File::open(path.as_ref())?;
        if let Ok(meta) = file.metadata() {
            advise_sequential_read(&file, meta.len());
        }
        Ok(file)
    }
    #[cfg(not(any(unix, windows)))]
    {
        File::open(path.as_ref())
    }
}

/// Opens a file for high-throughput sequential writing with platform-optimized kernel flags.
///
/// On Windows, sets `FILE_FLAG_SEQUENTIAL_SCAN` (0x08000000) to inform the Windows Cache Manager
/// to optimize dirty page flushes and writebacks for sequential streaming.
/// On Linux/Android, opens the file with read/write/create.
pub fn open_sequential_write<P: AsRef<Path>>(path: P) -> std::io::Result<File> {
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        const FILE_FLAG_SEQUENTIAL_SCAN: u32 = 0x08000000;
        std::fs::OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .custom_flags(FILE_FLAG_SEQUENTIAL_SCAN)
            .open(path.as_ref())
    }
    #[cfg(not(windows))]
    {
        std::fs::OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .open(path.as_ref())
    }
}

pub fn preallocate_file(file: &File, file_size: u64) -> std::io::Result<()> {
    // Always set logical size first — required for read_exact / file cursor operations to work
    file.set_len(file_size)?;

    #[cfg(any(target_os = "linux", target_os = "android"))]
    if let Ok(len) = libc::off_t::try_from(file_size) {
        if len > 0 {
            use std::os::unix::io::AsRawFd;
            let fd = file.as_raw_fd();
            // Use kernel fallocate(2) instead of posix_fallocate(3): filesystems without
            // native extent allocation (e.g., ntfs-3g fuseblk, exfat) return EOPNOTSUPP
            // instead of falling back to a blocking zero-fill write across the whole file.
            let ret = unsafe { libc::fallocate(fd, 0, 0, len) };
            if ret != 0 {
                let err = std::io::Error::last_os_error();
                match err.raw_os_error() {
                    Some(code)
                        if code == libc::EOPNOTSUPP
                            || code == libc::EINVAL
                            || code == libc::ENOSYS => {}
                    _ => return Err(err),
                }
            }
        }
    }

    #[cfg(all(unix, not(any(target_os = "linux", target_os = "android"))))]
    if let Ok(len) = libc::off_t::try_from(file_size) {
        if len > 0 {
            use std::os::unix::io::AsRawFd;
            let fd = file.as_raw_fd();
            // Advisory: pre-allocate contiguous blocks to avoid fragmentation and random write stalls
            let ret = unsafe { libc::posix_fallocate(fd, 0, len) };
            if ret != 0 && ret != libc::EOPNOTSUPP && ret != libc::EINVAL {
                return Err(std::io::Error::from_raw_os_error(ret));
            }
        }
    }

    #[cfg(windows)]
    {
        use std::os::windows::io::AsRawHandle;
        #[repr(C)]
        struct FILE_ALLOCATION_INFO {
            allocation_size: i64,
        }
        extern "system" {
            fn SetFileInformationByHandle(
                h_file: *mut std::ffi::c_void,
                file_information_class: i32,
                lp_file_information: *const std::ffi::c_void,
                dw_buffer_size: u32,
            ) -> i32;
        }
        const FILE_ALLOCATION_INFO_CLASS: i32 = 5;
        let info = FILE_ALLOCATION_INFO {
            allocation_size: file_size as i64,
        };
        unsafe {
            let res = SetFileInformationByHandle(
                file.as_raw_handle() as _,
                FILE_ALLOCATION_INFO_CLASS,
                &info as *const _ as _,
                std::mem::size_of::<FILE_ALLOCATION_INFO>() as u32,
            );
            if res == 0 {
                log::debug!(
                    "Advisory FILE_ALLOCATION_INFO call returned 0: {}",
                    std::io::Error::last_os_error()
                );
            }
        }
    }
    Ok(())
}

/// Writes bytes at a specific 64-bit file offset using atomic positional I/O without seeking.
///
/// On Windows, leverages `FileExt::seek_write` (`WriteFile` with `OVERLAPPED` offset) to write
/// concurrently across multiple threads without locking or altering the file pointer.
/// On POSIX / Linux / Android, uses `FileExt::write_all_at` (`pwrite`).
pub fn write_at_offset(file: &File, offset: u64, buf: &[u8]) -> std::io::Result<()> {
    #[cfg(windows)]
    {
        use std::os::windows::fs::FileExt;
        let mut curr_offset = offset;
        let mut remaining = buf;
        while !remaining.is_empty() {
            let written = file.seek_write(remaining, curr_offset)?;
            if written == 0 {
                return Err(std::io::Error::new(
                    std::io::ErrorKind::WriteZero,
                    "failed to write whole buffer",
                ));
            }
            remaining = &remaining[written..];
            curr_offset += written as u64;
        }
        Ok(())
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::FileExt;
        file.write_all_at(buf, offset)
    }
}

/// Sanitizes an untrusted incoming filename to prevent path traversal (TRD §12, C1).
///
/// Strips directory components (`/`, `\`), traversal markers (`..`, `.`),
/// invalid filesystem characters, control characters, and leading/trailing whitespace/dots.
pub fn sanitize_filename(name: &str) -> String {
    // 1. Take only the file name component (removes any directory path prefix on Windows and POSIX)
    let normalized = name.replace('\\', "/");
    let base = Path::new(&normalized)
        .file_name()
        .and_then(|f| f.to_str())
        .unwrap_or(&normalized);

    // 2. Filter out control characters, nulls, and illegal path separators
    let filtered: String = base
        .chars()
        .filter(|c| !c.is_control() && *c != '/' && *c != '\\' && *c != '\0' && *c != ':')
        .collect();

    // 3. Trim whitespace and dots which could cause issues on Windows / POSIX
    let trimmed = filtered.trim().trim_matches('.').to_string();

    // 4. Reject relative path specifiers and empty names
    if trimmed.is_empty() || trimmed == "." || trimmed == ".." {
        "download_unnamed".to_string()
    } else {
        trimmed
    }
}

/// Resolves and validates that the target file and `.part` file reside strictly within `dest_dir`.
pub fn resolve_secure_paths<P: AsRef<Path>>(
    dest_dir: P,
    file_name: &str,
) -> Result<(std::path::PathBuf, std::path::PathBuf), std::io::Error> {
    let dest = dest_dir.as_ref();
    let safe_name = sanitize_filename(file_name);
    let part_path = dest.join(format!("{}.part", safe_name));
    let final_path = dest.join(&safe_name);

    if !part_path.starts_with(dest) || !final_path.starts_with(dest) {
        return Err(std::io::Error::new(
            std::io::ErrorKind::PermissionDenied,
            format!(
                "Path traversal attempt detected in filename: {:?}",
                file_name
            ),
        ));
    }

    Ok((part_path, final_path))
}

#[cfg(target_os = "linux")]
fn is_btrfs(path: &Path) -> bool {
    use std::ffi::CString;
    use std::os::unix::ffi::OsStrExt;

    let probe_dir = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    let Ok(c_path) = CString::new(probe_dir.as_os_str().as_bytes()) else {
        return false;
    };
    let mut stat: libc::statfs = unsafe { std::mem::zeroed() };
    let rc = unsafe { libc::statfs(c_path.as_ptr(), &mut stat) };
    rc == 0 && ((stat.f_type as u64) & 0xFFFF_FFFF) == ((libc::BTRFS_SUPER_MAGIC as u64) & 0xFFFF_FFFF)
}

/// Promotes a verified `.part` file to `final_path`.
/// On Linux Btrfs, removes any pre-existing non-directory target file before renaming
/// so `btrfs_rename` does not stall with a full synchronous page-cache flush.
pub fn replace_with_part(part_path: &Path, final_path: &Path) -> std::io::Result<()> {
    #[cfg(target_os = "linux")]
    if let Ok(meta) = std::fs::symlink_metadata(final_path) {
        if !meta.is_dir() && is_btrfs(final_path) {
            if let Err(err) = std::fs::remove_file(final_path) {
                if err.kind() != std::io::ErrorKind::NotFound {
                    log::debug!(
                        "Pre-rename remove_file skipped for {:?}: {}",
                        final_path,
                        err
                    );
                }
            }
        }
    }
    std::fs::rename(part_path, final_path)
}

/// Async wrapper around `replace_with_part` so finalization never blocks a Tokio worker thread.
pub async fn replace_with_part_async(
    part_path: std::path::PathBuf,
    final_path: std::path::PathBuf,
) -> std::io::Result<()> {
    tokio::task::spawn_blocking(move || replace_with_part(&part_path, &final_path))
        .await
        .map_err(|e| {
            std::io::Error::new(
                std::io::ErrorKind::Other,
                format!("Finalize file rename task failed: {}", e),
            )
        })?
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    #[test]
    fn test_open_sequential_read() {
        let temp_dir = tempfile::tempdir().unwrap();
        let file_path = temp_dir.path().join("test_sequential.bin");
        {
            let mut f = File::create(&file_path).unwrap();
            f.write_all(b"SEQUENTIAL_DATA_TEST_12345").unwrap();
        }

        let file = open_sequential_read(&file_path).expect("Should open sequential file");
        let meta = file.metadata().unwrap();
        advise_sequential_read(&file, meta.len());
        assert_eq!(meta.len(), 26);
    }

    #[test]
    fn test_sanitize_filename_traversal_prevention() {
        assert_eq!(sanitize_filename("../../etc/passwd"), "passwd");
        assert_eq!(
            sanitize_filename("..\\..\\Windows\\System32\\cmd.exe"),
            "cmd.exe"
        );
        assert_eq!(sanitize_filename("/var/log/syslog"), "syslog");
        assert_eq!(sanitize_filename("C:\\Users\\Admin\\evil.bat"), "evil.bat");
        assert_eq!(sanitize_filename("..."), "download_unnamed");
        assert_eq!(sanitize_filename(".."), "download_unnamed");
        assert_eq!(sanitize_filename("."), "download_unnamed");
        assert_eq!(sanitize_filename("  my report.pdf  "), "my report.pdf");
        assert_eq!(sanitize_filename("my\0evil\nfile.txt"), "myevilfile.txt");
    }

    #[test]
    fn test_resolve_secure_paths() {
        let temp_dir = tempfile::tempdir().unwrap();
        let dest = temp_dir.path();
        let (part, final_p) = resolve_secure_paths(dest, "../../evil.sh").unwrap();
        assert!(part.starts_with(dest));
        assert!(final_p.starts_with(dest));
        assert_eq!(final_p.file_name().unwrap(), "evil.sh");
        assert_eq!(part.file_name().unwrap(), "evil.sh.part");
    }

    #[test]
    fn test_preallocate_file_empty_and_nonempty() {
        let temp_dir = tempfile::tempdir().unwrap();

        let empty_path = temp_dir.path().join("empty.bin");
        let empty_file = open_sequential_write(&empty_path).unwrap();
        preallocate_file(&empty_file, 0).unwrap();
        assert_eq!(empty_file.metadata().unwrap().len(), 0);

        let sized_path = temp_dir.path().join("sized.bin");
        let sized_file = open_sequential_write(&sized_path).unwrap();
        let target_len = 2 * 1024 * 1024u64;
        preallocate_file(&sized_file, target_len).unwrap();
        assert_eq!(sized_file.metadata().unwrap().len(), target_len);

        write_at_offset(&sized_file, 1024 * 1024, b"PROBE").unwrap();
        assert_eq!(sized_file.metadata().unwrap().len(), target_len);
    }

    #[test]
    fn test_replace_with_part_new_and_overwrite() {
        let temp_dir = tempfile::tempdir().unwrap();
        let part = temp_dir.path().join("movie.mp4.part");
        let dst = temp_dir.path().join("movie.mp4");

        std::fs::write(&part, b"fresh-bytes").unwrap();
        replace_with_part(&part, &dst).unwrap();
        assert!(!part.exists());
        assert_eq!(std::fs::read(&dst).unwrap(), b"fresh-bytes");

        std::fs::write(&part, b"updated-bytes").unwrap();
        replace_with_part(&part, &dst).unwrap();
        assert!(!part.exists());
        assert_eq!(std::fs::read(&dst).unwrap(), b"updated-bytes");

        let dir_target = temp_dir.path().join("existing_dir");
        std::fs::create_dir(&dir_target).unwrap();
        std::fs::write(&part, b"cannot-replace-dir").unwrap();
        assert!(replace_with_part(&part, &dir_target).is_err());
        assert!(dir_target.is_dir());
    }
}
