use rusqlite::{Connection, params};

/// Open (or create) the db. Deployments still `running` were cut by a crash or restart
pub fn open(path: &str) -> rusqlite::Result<Connection> {
    let conn = Connection::open(path)?;
    conn.execute_batch(
        "
        CREATE TABLE IF NOT EXISTS deployments (
                   id          INTEGER PRIMARY KEY,
                   host        TEXT NOT NULL,
                   image       TEXT NOT NULL,      -- what the user asked for (tag)
                   digest      TEXT,               -- what actually ran; NULL if pull failed
                   replicas    INTEGER NOT NULL,
                   status      TEXT NOT NULL CHECK (status IN ('running','succeeded','failed')),
                   error       TEXT,
                   started_at  TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now')),
                   finished_at TEXT
                 );
                 -- progress log of each Deployment, the same lines SSE sends
                 CREATE TABLE IF NOT EXISTS events (
                   deployment_id INTEGER NOT NULL REFERENCES deployments(id),
                   at            TEXT NOT NULL,
                   step          TEXT NOT NULL,
                   detail        TEXT NOT NULL
                 );
                 UPDATE deployments SET status = 'failed', error = 'interrupted',
                   finished_at = strftime('%Y-%m-%dT%H:%M:%fZ','now')
                 WHERE status = 'running';
    ",
    )?;
    Ok(conn)
}

/// Record a new Deployment
/// return its id
pub fn start(conn: &Connection, host: &str, image: &str, replicas: u8) -> rusqlite::Result<i64> {
    conn.execute(
        "
        INSERT INTO deployments (host, image, replicas, status) VALUES (?1, ?2, ?3, 'running');
    ",
        params![host, image, replicas],
    )?;
    Ok(conn.last_insert_rowid())
}

pub fn set_digest(conn: &Connection, id: i64, digest: &str) -> rusqlite::Result<()> {
    conn.execute(
        "UPDATE deployments SET digest = ?1 WHERE id = ?2",
        params![digest, id],
    )?;
    Ok(())
}

/// `error` = None -> succeeded
pub fn finish(conn: &Connection, id: i64, error: Option<&str>) -> rusqlite::Result<()> {
    conn.execute(
        "
        UPDATE deployments SET status = ?1, error = ?2,
        finished_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now')
        WHERE id = ?3
    ",
        params![
            if error.is_none() {
                "succeeded"
            } else {
                "failed"
            },
            error,
            id
        ],
    )?;
    Ok(())
}

pub fn add_event(conn: &Connection, id: i64, at: &str, step: &str, detail: &str) -> rusqlite::Result<()> {
    conn.execute(
        "INSERT INTO events (deployment_id, at, step, detail) VALUES (?1, ?2, ?3, ?4)",
        params![id, at, step, detail],
    )?;
    Ok(())
}

/// Progress log of one Deployment, oldest first, in the SSE event shape
pub fn events(conn: &Connection, id: i64) -> rusqlite::Result<Vec<serde_json::Value>> {
    let mut stmt = conn.prepare(
        "SELECT e.at, e.step, e.detail, d.host FROM events e JOIN deployments d ON d.id = e.deployment_id
         WHERE e.deployment_id = ?1 ORDER BY e.rowid",
    )?;
    let rows = stmt.query_map([id], |r| {
        Ok(serde_json::json!({
            "id": id,
            "at": r.get::<_, String>(0)?,
            "step": r.get::<_, String>(1)?,
            "detail": r.get::<_, String>(2)?,
            "host": r.get::<_, String>(3)?,
        }))
    })?;
    rows.collect()
}

/// Newest Deployments first, for the UI
pub fn recent(conn: &Connection, limit: u32) -> rusqlite::Result<Vec<serde_json::Value>> {
    let mut stmt = conn.prepare(
        "SELECT id, host, image, digest, status, error, started_at, finished_at
         FROM deployments ORDER BY id DESC LIMIT ?1",
    )?;
    let rows = stmt.query_map([limit], |r| {
        Ok(serde_json::json!({
            "id": r.get::<_, i64>(0)?,
            "host": r.get::<_, String>(1)?,
            "image": r.get::<_, String>(2)?,
            "digest": r.get::<_, Option<String>>(3)?,
            "status": r.get::<_, String>(4)?,
            "error": r.get::<_, Option<String>>(5)?,
            "started_at": r.get::<_, String>(6)?,
            "finished_at": r.get::<_, Option<String>>(7)?,
        }))
    })?;
    rows.collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn records_deployments_and_marks_interrupted_on_reopen() {
        let path = std::env::temp_dir().join(format!("minipaas-test-{}.db", std::process::id()));
        let path = path.to_str().unwrap();
        let _ = std::fs::remove_file(path);

        let conn = open(path).unwrap();
        let ok = start(&conn, "a.localhost", "img:v1", 1).unwrap();
        set_digest(&conn, ok, "img@sha256:1").unwrap();
        finish(&conn, ok, None).unwrap();
        add_event(&conn, ok, "t1", "pulling", "img:v1").unwrap();
        add_event(&conn, ok, "t2", "succeeded", "").unwrap();
        let log = events(&conn, ok).unwrap();
        assert_eq!(log.len(), 2);
        assert_eq!(log[0]["step"], "pulling");
        assert_eq!(log[1]["host"], "a.localhost");
        let cut = start(&conn, "a.localhost", "img:v2", 1).unwrap();
        drop(conn); // "crash" while `cut` is running

        let conn = open(path).unwrap();
        let status = |id: i64| -> (String, Option<String>) {
            conn.query_row(
                "SELECT status, error FROM deployments WHERE id = ?1",
                [id],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .unwrap()
        };
        assert_eq!(status(ok), ("succeeded".into(), None));
        assert_eq!(status(cut), ("failed".into(), Some("interrupted".into())));
        std::fs::remove_file(path).unwrap();
    }
}
