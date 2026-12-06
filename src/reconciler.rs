use crate::{config::Config, database::Database};
use std::{fs, path::Path};
use tracing::{info, warn};

pub fn reconcile(cfg: &Config, db: &Database) -> Result<(), Box<dyn std::error::Error>> {
    let mut count = 0usize;
    walk(&cfg.source_dir, &cfg.source_dir, cfg, db, &mut count)?;
    info!("Reconciliation queued/checked {count} files");
    Ok(())
}

fn walk(root: &Path, dir: &Path, cfg: &Config, db: &Database, count: &mut usize)
    -> Result<(), Box<dyn std::error::Error>>
{
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        let path = entry.path();
        if cfg.should_ignore(&path) { continue; }
        let ty = entry.file_type()?;
        if ty.is_symlink() { continue; }
        if ty.is_dir() {
            walk(root, &path, cfg, db, count)?;
        } else if ty.is_file() {
            let meta = entry.metadata()?;
            let modified = meta.modified().ok()
                .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                .map(|d| d.as_nanos() as i128).unwrap_or(0);
            let changed = match db.known_state(&path)? {
                Some((size, mtime)) => size != meta.len() || mtime != modified.to_string(),
                None => true,
            };
            if changed {
                db.enqueue(&path)?;
                *count += 1;
            }
        }
    }
    let _ = root;
    Ok(())
}
