use crate::config::Config;
use std::{fs, io, path::{Path, PathBuf}, thread, time::Duration};

pub fn copy_stable(cfg: &Config, source: &Path) -> Result<(u64, i128), Box<dyn std::error::Error>> {
    if !source.exists() || !source.is_file() {
        return Err("source file no longer exists".into());
    }

    let first = fs::metadata(source)?;
    thread::sleep(Duration::from_secs(cfg.stable_check_interval_secs));
    let second = fs::metadata(source)?;
    if first.len() != second.len() || modified_ns(&first) != modified_ns(&second) {
        return Err("file is still changing".into());
    }

    let relative = source.strip_prefix(&cfg.source_dir)?;
    let target = cfg.icloud_dir.join(relative);
    let parent = target.parent().ok_or("invalid target path")?;
    fs::create_dir_all(parent)?;

    let temp = temp_path(&target);
    fs::copy(source, &temp)?;
    let after = fs::metadata(source)?;
    if after.len() != second.len() || modified_ns(&after) != modified_ns(&second) {
        let _ = fs::remove_file(&temp);
        return Err("source changed during copy".into());
    }
    fs::rename(&temp, &target)?;
    Ok((after.len(), modified_ns(&after)))
}

fn modified_ns(meta: &fs::Metadata) -> i128 {
    meta.modified().ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_nanos() as i128).unwrap_or(0)
}
fn temp_path(target: &Path) -> PathBuf {
    let mut name = target.file_name().unwrap_or_default().to_os_string();
    name.push(".mac-file-sync-tmp");
    target.with_file_name(name)
}
