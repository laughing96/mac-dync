mod config;
mod database;
mod reconciler;
mod syncer;
mod watcher;
mod worker;

use std::{
    path::PathBuf,
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc,
    },
    thread,
    time::Duration,
};
use tracing::{error, info};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "mac_file_sync=info".into()),
        )
        .init();

    let config_path = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "config/config.toml".to_string());
    let cfg = config::Config::load(&config_path)?;
    cfg.validate()?;

    std::fs::create_dir_all(&cfg.icloud_dir)?;
    let app_support = dirs_fallback()?;
    std::fs::create_dir_all(&app_support)?;
    let db_path = app_support.join("mac-sync.db");
    let db = database::Database::new(&db_path)?;

    let running = Arc::new(AtomicBool::new(true));
    let flag = running.clone();
    ctrlc::set_handler(move || {
        flag.store(false, Ordering::SeqCst);
        info!("Shutdown requested");
    })?;

    info!("Source: {}", cfg.source_dir.display());
    info!("iCloud target: {}", cfg.icloud_dir.display());
    info!("Database: {}", db_path.display());

    // Startup reconciliation repairs events missed while the app was stopped.
    if let Err(e) = reconciler::reconcile(&cfg, &db) {
        error!("Startup reconciliation failed: {e}");
    }

    let watcher = watcher::start(&cfg, db.clone(), running.clone())?;
    let worker_cfg = cfg.clone();
    let worker_db = db.clone();
    let worker_running = running.clone();
    let worker_thread = thread::spawn(move || {
        worker::run(worker_cfg, worker_db, worker_running);
    });

    let mut last_reconcile = std::time::Instant::now();
    while running.load(Ordering::SeqCst) {
        thread::sleep(Duration::from_secs(1));
        if last_reconcile.elapsed() >= Duration::from_secs(cfg.reconcile_interval_secs) {
            if let Err(e) = reconciler::reconcile(&cfg, &db) {
                error!("Periodic reconciliation failed: {e}");
            }
            last_reconcile = std::time::Instant::now();
        }
    }

    drop(watcher);
    let _ = worker_thread.join();
    info!("Stopped");
    Ok(())
}

fn dirs_fallback() -> Result<PathBuf, Box<dyn std::error::Error>> {
    let home = std::env::var("HOME")?;
    Ok(PathBuf::from(home)
        .join("Library")
        .join("Application Support")
        .join("MacFileSync"))
}
