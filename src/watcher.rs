use crate::{config::Config, database::Database};
use notify::{RecommendedWatcher, RecursiveMode, Watcher};
use std::{sync::{atomic::{AtomicBool, Ordering}, Arc}, thread, time::Duration};
use tracing::{error, warn};

pub fn start(cfg: &Config, db: Database, running: Arc<AtomicBool>)
    -> notify::Result<RecommendedWatcher>
{
    let root = cfg.source_dir.clone();
    let config = cfg.clone();
    let mut watcher = notify::recommended_watcher(move |res: notify::Result<notify::Event>| {
        match res {
            Ok(event) => {
                for path in event.paths {
                    if path.starts_with(&root) && !config.should_ignore(&path) {
                        // Deleted paths are deliberately not propagated to iCloud in this MVP.
                        if path.is_file() {
                            if let Err(e) = db.enqueue(&path) { error!("Queue event: {e}"); }
                        }
                    }
                }
            }
            Err(e) => warn!("Filesystem watcher error: {e}"),
        }
    })?;
    watcher.watch(&cfg.source_dir, RecursiveMode::Recursive)?;

    // Keep the watcher owned by main; this lightweight thread only observes shutdown.
    let _ = thread::Builder::new().name("watcher-liveness".into()).spawn(move || {
        while running.load(Ordering::SeqCst) { thread::sleep(Duration::from_secs(5)); }
    });
    Ok(watcher)
}
