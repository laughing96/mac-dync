use crate::{config::Config, database::Database, syncer};
use std::{path::PathBuf, sync::{atomic::{AtomicBool, Ordering}, Arc}, thread, time::Duration};
use tracing::{error, info, warn};

pub fn run(cfg: Config, db: Database, running: Arc<AtomicBool>) {
    while running.load(Ordering::SeqCst) {
        match db.claim() {
            Ok(Some(task)) => {
                let path = PathBuf::from(&task.path);
                // Small debounce window coalesces rapid editor save events.
                thread::sleep(Duration::from_secs(cfg.event_debounce_secs));
                match syncer::copy_stable(&cfg, &path) {
                    Ok((size, mtime)) => {
                        if let Err(e) = db.success(&path, size, mtime) {
                            error!("Persist success state for {}: {e}", path.display());
                        } else {
                            info!("Synced {}", path.display());
                        }
                    }
                    Err(e) => {
                        warn!("Sync failed for {}: {e}", path.display());
                        if let Err(db_err) = db.retry(&path, cfg.retry_delay_secs, &e.to_string()) {
                            error!("Persist retry state: {db_err}");
                        }
                    }
                }
            }
            Ok(None) => thread::sleep(Duration::from_millis(500)),
            Err(e) => {
                error!("Queue error: {e}");
                thread::sleep(Duration::from_secs(2));
            }
        }
    }
}
