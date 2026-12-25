use std::fs::{self, File};
use std::io;
use std::path::{Component, Path, PathBuf};
use std::process::Command;
use std::thread;
use std::time::Duration;

use zip::ZipArchive;

pub const DEFAULT_RETRY_ATTEMPTS: usize = 20;
pub const DEFAULT_RETRY_DELAY: Duration = Duration::from_millis(250);

pub fn apply_zip_package(
    package_path: &Path,
    target_directory: &Path,
    max_retry_attempts: usize,
    retry_delay: Duration,
) -> io::Result<()> {
    if !package_path.exists() {
        return Err(io::Error::new(
            io::ErrorKind::NotFound,
            format!("Update package was not found: {}", package_path.display()),
        ));
    }

    fs::create_dir_all(target_directory)?;
    let canonical_target = target_directory.canonicalize()?;

    let file = File::open(package_path)?;
    let mut archive = ZipArchive::new(file)
        .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e.to_string()))?;

    for idx in 0..archive.len() {
        let mut entry = archive
            .by_index(idx)
            .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e.to_string()))?;
        let name = entry
            .name()
            .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e.to_string()))?
            .into_owned();
        if name.is_empty() {
            continue;
        }

        let destination = safe_join(&canonical_target, &name)?;
        if entry.is_dir() || name.ends_with('/') || name.ends_with('\\') {
            fs::create_dir_all(&destination)?;
            continue;
        }

        if let Some(parent) = destination.parent() {
            fs::create_dir_all(parent)?;
        }

        extract_with_retry(&mut entry, &destination, max_retry_attempts, retry_delay)?;
    }

    Ok(())
}

fn safe_join(base: &Path, relative_entry: &str) -> io::Result<PathBuf> {
    let normalized = relative_entry.replace('\\', "/");
    let rel_path = Path::new(&normalized);
    let mut result = base.to_path_buf();

    for component in rel_path.components() {
        match component {
            Component::Normal(part) => result.push(part),
            Component::CurDir => {}
            Component::ParentDir | Component::RootDir | Component::Prefix(_) => {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    format!("Archive entry '{relative_entry}' resolves outside the target directory."),
                ));
            }
        }
    }

    Ok(result)
}

fn extract_with_retry(
    entry: &mut zip::read::ZipFile<'_, File>,
    destination: &Path,
    max_retry_attempts: usize,
    retry_delay: Duration,
) -> io::Result<()> {
    let attempts = max_retry_attempts.max(1);
    let temp_dest = destination.with_file_name(format!(
        "{}.updating",
        destination
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("file")
    ));

    let mut buffer = Vec::new();
    io::Read::read_to_end(entry, &mut buffer)?;

    for attempt in 1..=attempts {
        match write_and_replace(&temp_dest, destination, &buffer) {
            Ok(()) => return Ok(()),
            Err(_) if attempt < attempts => {
                cleanup_best_effort(&temp_dest);
                thread::sleep(retry_delay);
            }
            Err(err) => {
                cleanup_best_effort(&temp_dest);
                return Err(err);
            }
        }
    }

    Ok(())
}

fn write_and_replace(temp: &Path, destination: &Path, bytes: &[u8]) -> io::Result<()> {
    fs::write(temp, bytes)?;
    fs::rename(temp, destination)
}

pub fn launch_updated_executable(target_directory: &Path, executable_name: &str) -> io::Result<()> {
    let full_target = target_directory.canonicalize()?;
    let exe_path = full_target.join(executable_name);
    if !exe_path.exists() {
        return Err(io::Error::new(
            io::ErrorKind::NotFound,
            format!("Updated executable was not found: {}", exe_path.display()),
        ));
    }

    Command::new(exe_path)
        .current_dir(full_target)
        .spawn()?;
    Ok(())
}

pub fn cleanup_best_effort(path: &Path) {
    if path.is_dir() {
        let _ = fs::remove_dir_all(path);
    } else if path.is_file() {
        let _ = fs::remove_file(path);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use zip::write::SimpleFileOptions;

    #[test]
    fn applies_valid_zip_and_blocks_path_traversal() {
        let temp = tempfile::tempdir().unwrap();
        let target = temp.path().join("target");
        let good_zip = temp.path().join("good.zip");
        {
            let file = File::create(&good_zip).unwrap();
            let mut writer = zip::ZipWriter::new(file);
            writer
                .start_file("sub/hello.txt", SimpleFileOptions::default())
                .unwrap();
            writer.write_all(b"updated").unwrap();
            writer.finish().unwrap();
        }

        apply_zip_package(&good_zip, &target, 2, Duration::from_millis(5)).unwrap();
        assert_eq!(
            fs::read_to_string(target.join("sub/hello.txt")).unwrap(),
            "updated"
        );

        let bad_zip = temp.path().join("bad.zip");
        {
            let file = File::create(&bad_zip).unwrap();
            let mut writer = zip::ZipWriter::new(file);
            writer
                .start_file("../escape.txt", SimpleFileOptions::default())
                .unwrap();
            writer.write_all(b"nope").unwrap();
            writer.finish().unwrap();
        }
        assert!(apply_zip_package(&bad_zip, &target, 1, Duration::from_millis(1)).is_err());
    }
}
