use rusqlite::{Connection, params};

/// `removed` = a history row for deleting the App (not a deploy), so the history shows it
const DEPLOYMENTS: &str = "
                   id          INTEGER PRIMARY KEY,
                   host        TEXT NOT NULL,
                   image       TEXT NOT NULL,      -- what the user asked for (tag)
                   digest      TEXT,               -- what actually ran; NULL if pull failed
                   replicas    INTEGER NOT NULL,
                   status      TEXT NOT NULL CHECK (status IN ('running','succeeded','failed','removed')),
                   error       TEXT,
                   started_at  TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now')),
                   finished_at TEXT";

/// Open (or create) the db. Deployments still `running` were cut by a crash or restart
pub fn open(path: &str) -> rusqlite::Result<Connection> {
    let conn = Connection::open(path)?;
    // a db from before 'removed': SQLite cannot change a CHECK, so copy into a new table
    let old: Option<String> = conn
        .query_row(
            "SELECT sql FROM sqlite_master WHERE name = 'deployments'",
            [],
            |r| r.get(0),
        )
        .ok();
    if old.is_some_and(|sql| !sql.contains("'removed'")) {
        // events reference deployments: foreign keys off while the table is swapped (the SQLite way)
        let fk: bool = conn.query_row("PRAGMA foreign_keys", [], |r| r.get(0))?;
        conn.execute_batch(&format!(
            "PRAGMA foreign_keys = OFF;
             BEGIN;
             CREATE TABLE deployments_new ({DEPLOYMENTS});
             INSERT INTO deployments_new SELECT * FROM deployments;
             DROP TABLE deployments;
             ALTER TABLE deployments_new RENAME TO deployments;
             COMMIT;
             PRAGMA foreign_keys = {};",
            if fk { "ON" } else { "OFF" }
        ))?;
    }
    conn.execute_batch(&format!(
        "
        CREATE TABLE IF NOT EXISTS deployments ({DEPLOYMENTS});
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
    "
    ))?;
    Ok(conn)
}

/// History row for a deleted App. `image`/`digest` = the Version that was serving (None if it never served)
pub struct Removal<'a> {
    pub host: &'a str,
    pub image: &'a str,
    pub digest: Option<&'a str>,
    pub replicas: usize,
    pub at: &'a str,
    pub detail: &'a str,
}

/// Record that an App was deleted: a finished history row with one `removed` event.
pub fn removed(conn: &Connection, r: &Removal) -> rusqlite::Result<i64> {
    conn.execute(
        "INSERT INTO deployments (host, image, digest, replicas, status, started_at, finished_at)
         VALUES (?1, ?2, ?3, ?4, 'removed', ?5, ?5)",
        params![r.host, r.image, r.digest, r.replicas as i64, r.at],
    )?;
    let id = conn.last_insert_rowid();
    let e = Event {
        at: r.at,
        step: "removed",
        detail: r.detail,
    };
    add_event(conn, id, &e)?;
    Ok(id)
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

/// One line of a Deployment's progress log
pub struct Event<'a> {
    pub at: &'a str,
    pub step: &'a str,
    pub detail: &'a str,
}

pub fn add_event(conn: &Connection, id: i64, e: &Event) -> rusqlite::Result<()> {
    conn.execute(
        "INSERT INTO events (deployment_id, at, step, detail) VALUES (?1, ?2, ?3, ?4)",
        params![id, e.at, e.step, e.detail],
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

const COLS: &str = "id, host, image, digest, status, error, started_at, finished_at";

/// Newest Deployments first, for the UI; `host` = only that App's
pub fn recent(
    conn: &Connection,
    limit: u32,
    host: Option<&str>,
) -> rusqlite::Result<Vec<serde_json::Value>> {
    let mut stmt = conn.prepare(&format!(
        "SELECT {COLS} FROM deployments WHERE ?2 IS NULL OR host = ?2 ORDER BY id DESC LIMIT ?1"
    ))?;
    let rows = stmt.query_map(rusqlite::params![limit, host], row)?;
    rows.collect()
}

/// One Deployment, None if there is no such id
pub fn get(conn: &Connection, id: i64) -> rusqlite::Result<Option<serde_json::Value>> {
    use rusqlite::OptionalExtension;
    conn.query_row(
        &format!("SELECT {COLS} FROM deployments WHERE id = ?1"),
        [id],
        row,
    )
    .optional()
}

/// Last succeeded Deployment of `host`: the Version that serves it
pub fn current(conn: &Connection, host: &str) -> rusqlite::Result<Option<serde_json::Value>> {
    use rusqlite::OptionalExtension;
    conn.query_row(
        &format!("SELECT {COLS} FROM deployments WHERE host = ?1 AND status = 'succeeded' ORDER BY id DESC LIMIT 1"),
        [host],
        row,
    )
    .optional()
}

fn row(r: &rusqlite::Row) -> rusqlite::Result<serde_json::Value> {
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
        for (at, step, detail) in [("t1", "pulling", "img:v1"), ("t2", "succeeded", "")] {
            add_event(&conn, ok, &Event { at, step, detail }).unwrap();
        }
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

        // per-App history, one row, the Version that serves
        start(&conn, "b.localhost", "other:1", 1).unwrap();
        let a = recent(&conn, 10, Some("a.localhost")).unwrap();
        assert_eq!(
            a.iter()
                .map(|d| d["id"].as_i64().unwrap())
                .collect::<Vec<_>>(),
            [cut, ok]
        );
        assert_eq!(recent(&conn, 10, None).unwrap().len(), 3);
        assert_eq!(get(&conn, ok).unwrap().unwrap()["digest"], "img@sha256:1");
        assert!(get(&conn, 999).unwrap().is_none());
        assert_eq!(current(&conn, "a.localhost").unwrap().unwrap()["id"], ok);
        assert!(current(&conn, "b.localhost").unwrap().is_none());
        std::fs::remove_file(path).unwrap();
    }

    #[test]
    fn old_db_gets_removed_status_and_keeps_its_rows() {
        let path = std::env::temp_dir().join(format!("minipaas-old-{}.db", std::process::id()));
        let path = path.to_str().unwrap();
        let _ = std::fs::remove_file(path);
        // schema before 'removed'
        let c = Connection::open(path).unwrap();
        c.execute_batch(
            "CREATE TABLE deployments (id INTEGER PRIMARY KEY, host TEXT NOT NULL, image TEXT NOT NULL,
               digest TEXT, replicas INTEGER NOT NULL,
               status TEXT NOT NULL CHECK (status IN ('running','succeeded','failed')),
               error TEXT, started_at TEXT NOT NULL DEFAULT 'x', finished_at TEXT);
             CREATE TABLE events (deployment_id INTEGER NOT NULL REFERENCES deployments(id),
               at TEXT NOT NULL, step TEXT NOT NULL, detail TEXT NOT NULL);
             INSERT INTO deployments (host, image, digest, replicas, status) VALUES ('a.localhost','img:1','img@sha256:1',1,'succeeded');
             INSERT INTO events VALUES (1, 't', 'succeeded', '');",
        )
        .unwrap();
        drop(c);

        let conn = open(path).unwrap();
        assert_eq!(current(&conn, "a.localhost").unwrap().unwrap()["id"], 1);
        assert_eq!(events(&conn, 1).unwrap().len(), 1);
        let r = Removal {
            host: "a.localhost",
            image: "img:1",
            digest: Some("img@sha256:1"),
            replicas: 1,
            at: "t2",
            detail: "containers removed: 1",
        };
        let id = removed(&conn, &r).unwrap();
        let d = get(&conn, id).unwrap().unwrap();
        assert_eq!(
            (d["status"].as_str(), d["finished_at"].as_str()),
            (Some("removed"), Some("t2"))
        );
        assert_eq!(events(&conn, id).unwrap()[0]["step"], "removed");
        assert_eq!(current(&conn, "a.localhost").unwrap().unwrap()["id"], 1); // removal is not a Version
        drop(conn);
        open(path).unwrap(); // reopening a migrated db changes nothing
        let _ = std::fs::remove_file(path);
    }
}
