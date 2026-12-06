use rusqlite::{params, Connection, OptionalExtension};
use std::{path::{Path, PathBuf}, sync::{Arc, Mutex}, time::{SystemTime, UNIX_EPOCH}};

#[derive(Clone)]
pub struct Database { path: PathBuf, conn: Arc<Mutex<Connection>> }

#[derive(Debug)]
pub struct Task { pub path: String }

fn now() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_secs() as i64
}

impl Database {
    pub fn new(path: &Path) -> rusqlite::Result<Self> {
        if let Some(parent) = path.parent() { std::fs::create_dir_all(parent).ok(); }
        let conn = Connection::open(path)?;
        conn.pragma_update(None, "journal_mode", "WAL")?;
        conn.pragma_update(None, "synchronous", "FULL")?;
        conn.pragma_update(None, "busy_timeout", 5000)?;
        conn.execute_batch("
            CREATE TABLE IF NOT EXISTS sync_tasks (
                path TEXT PRIMARY KEY,
                status TEXT NOT NULL DEFAULT 'PENDING',
                updated_at INTEGER NOT NULL,
                retry_after INTEGER NOT NULL DEFAULT 0,
                attempts INTEGER NOT NULL DEFAULT 0,
                last_error TEXT
            );
            CREATE TABLE IF NOT EXISTS file_states (
                path TEXT PRIMARY KEY,
                size INTEGER NOT NULL,
                modified_ns INTEGER NOT NULL,
                synced_at INTEGER NOT NULL
            );
        ")?;
        Ok(Self { path: path.to_path_buf(), conn: Arc::new(Mutex::new(conn)) })
    }

    pub fn enqueue(&self, path: &Path) -> rusqlite::Result<()> {
        let p = path.to_string_lossy().to_string();
        let c = self.conn.lock().unwrap();
        c.execute("INSERT INTO sync_tasks(path,status,updated_at,retry_after,attempts,last_error)
                   VALUES(?1,'PENDING',?2,0,0,NULL)
                   ON CONFLICT(path) DO UPDATE SET status='PENDING', updated_at=excluded.updated_at,
                   retry_after=0, last_error=NULL", params![p, now()])?;
        Ok(())
    }

    pub fn claim(&self) -> rusqlite::Result<Option<Task>> {
        let mut c = self.conn.lock().unwrap();
        let tx = c.transaction()?;
        let path: Option<String> = tx.query_row(
            "SELECT path FROM sync_tasks WHERE status IN ('PENDING','RETRY') AND retry_after<=?1
             ORDER BY updated_at LIMIT 1", [now()], |r| r.get(0)
        ).optional()?;
        if let Some(ref p) = path {
            tx.execute("UPDATE sync_tasks SET status='PROCESSING', updated_at=?2 WHERE path=?1", params![p, now()])?;
        }
        tx.commit()?;
        Ok(path.map(|path| Task { path }))
    }

    pub fn success(&self, path: &Path, size: u64, modified_ns: i128) -> rusqlite::Result<()> {
        let p = path.to_string_lossy().to_string();
        let c = self.conn.lock().unwrap();
        c.execute("DELETE FROM sync_tasks WHERE path=?1", [&p])?;
        c.execute("INSERT INTO file_states(path,size,modified_ns,synced_at) VALUES(?1,?2,?3,?4)
                   ON CONFLICT(path) DO UPDATE SET size=excluded.size, modified_ns=excluded.modified_ns, synced_at=excluded.synced_at",
                  params![p, size as i64, modified_ns.to_string(), now()])?;
        Ok(())
    }

    pub fn retry(&self, path: &Path, delay: u64, err: &str) -> rusqlite::Result<()> {
        let p = path.to_string_lossy().to_string();
        let c = self.conn.lock().unwrap();
        c.execute("UPDATE sync_tasks SET status='RETRY', attempts=attempts+1, retry_after=?2,
                   updated_at=?3, last_error=?4 WHERE path=?1",
                  params![p, now() + delay as i64, now(), err])?;
        Ok(())
    }

    pub fn known_state(&self, path: &Path) -> rusqlite::Result<Option<(u64, String)>> {
        let p = path.to_string_lossy().to_string();
        let c = self.conn.lock().unwrap();
        c.query_row("SELECT size,modified_ns FROM file_states WHERE path=?1", [&p],
            |r| Ok((r.get::<_, i64>(0)? as u64, r.get(1)?))).optional()
    }

    pub fn db_path(&self) -> &Path { &self.path }
}
