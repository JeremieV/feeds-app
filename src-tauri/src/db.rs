use keyring::Entry;
use rusqlite::OptionalExtension;
use rusqlite::Connection;
use serde::Serialize;
use std::path::PathBuf;
use std::sync::Mutex;

const KEYRING_SERVICE: &str = "feeds-turso";
const KEYRING_KEY_URL: &str = "url";
const KEYRING_KEY_AUTH_TOKEN: &str = "auth_token";

pub struct DbPaths {
    pub synced: PathBuf,
    pub local: PathBuf,
}

pub struct AppDb {
    pub paths: Mutex<DbPaths>,
}

impl AppDb {
    pub fn new(synced: PathBuf, local: PathBuf) -> Self {
        Self {
            paths: Mutex::new(DbPaths { synced, local }),
        }
    }

    fn synced_conn(&self) -> Result<Connection, String> {
        let paths = self.paths.lock().map_err(|e| e.to_string())?;
        Connection::open(&paths.synced).map_err(|e| e.to_string())
    }

    fn local_conn(&self) -> Result<Connection, String> {
        let paths = self.paths.lock().map_err(|e| e.to_string())?;
        Connection::open(&paths.local).map_err(|e| e.to_string())
    }
}

fn run_synced_migrations(conn: &Connection) -> Result<(), String> {
    conn.execute_batch(
        "
        CREATE TABLE IF NOT EXISTS subscriptions (
            id TEXT PRIMARY KEY,
            sort_order INTEGER UNIQUE NOT NULL,
            url TEXT UNIQUE NOT NULL,
            title TEXT NOT NULL DEFAULT '',
            last_read INTEGER,
            last_item_published INTEGER
        );
        CREATE TABLE IF NOT EXISTS remote_config (
            key TEXT PRIMARY KEY,
            value TEXT NOT NULL
        );
        ",
    )
    .map_err(|e| e.to_string())?;
    // Add link and description columns if missing (existing DBs)
    let _ = conn.execute("ALTER TABLE subscriptions ADD COLUMN link TEXT", []);
    let _ = conn.execute("ALTER TABLE subscriptions ADD COLUMN description TEXT", []);
    Ok(())
}

fn run_local_migrations(conn: &Connection) -> Result<(), String> {
    conn.execute_batch(
        "
        CREATE TABLE IF NOT EXISTS feed_items (
            id TEXT PRIMARY KEY,
            subscription_id TEXT NOT NULL,
            title TEXT NOT NULL DEFAULT '',
            link TEXT NOT NULL DEFAULT '',
            published_at INTEGER,
            content TEXT,
            fetched_at INTEGER NOT NULL,
            UNIQUE(subscription_id, link)
        );
        CREATE TABLE IF NOT EXISTS article_content (
            id TEXT PRIMARY KEY,
            feed_item_id TEXT NOT NULL,
            content TEXT NOT NULL,
            fetched_at INTEGER NOT NULL,
            FOREIGN KEY (feed_item_id) REFERENCES feed_items(id)
        );
        ",
    )
    .map_err(|e| e.to_string())?;
    Ok(())
}

pub fn init_dbs(synced_path: &std::path::Path, local_path: &std::path::Path) -> Result<(), String> {
    if let Some(parent) = synced_path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    if let Some(parent) = local_path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let synced = Connection::open(synced_path).map_err(|e| e.to_string())?;
    let local = Connection::open(local_path).map_err(|e| e.to_string())?;
    run_synced_migrations(&synced)?;
    run_local_migrations(&local)?;
    Ok(())
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Subscription {
    pub id: String,
    pub sort_order: i64,
    pub url: String,
    pub title: String,
    pub link: Option<String>,
    pub description: Option<String>,
    pub last_read: Option<i64>,
    pub last_item_published: Option<i64>,
}

pub fn get_subscriptions(db: &AppDb) -> Result<Vec<Subscription>, String> {
    let conn = db.synced_conn()?;
    let mut stmt = conn
        .prepare("SELECT id, sort_order, url, title, link, description, last_read, last_item_published FROM subscriptions ORDER BY sort_order ASC")
        .map_err(|e| e.to_string())?;
    let rows = stmt
        .query_map([], |row| {
            Ok(Subscription {
                id: row.get(0)?,
                sort_order: row.get(1)?,
                url: row.get(2)?,
                title: row.get(3)?,
                link: row.get(4)?,
                description: row.get(5)?,
                last_read: row.get(6)?,
                last_item_published: row.get(7)?,
            })
        })
        .map_err(|e| e.to_string())?;
    let mut out = Vec::new();
    for row in rows {
        out.push(row.map_err(|e| e.to_string())?);
    }
    Ok(out)
}

pub fn add_feed(db: &AppDb, url: String, title: Option<String>) -> Result<Subscription, String> {
    let conn = db.synced_conn()?;
    let next_order: i64 = conn
        .query_row(
            "SELECT COALESCE(MAX(sort_order), -1) + 1 FROM subscriptions",
            [],
            |row| row.get(0),
        )
        .map_err(|e| e.to_string())?;
    let id = uuid::Uuid::new_v4().to_string();
    let title = title.unwrap_or_default();
    conn.execute(
        "INSERT INTO subscriptions (id, sort_order, url, title, link, description, last_read, last_item_published) VALUES (?1, ?2, ?3, ?4, NULL, NULL, NULL, NULL)",
        rusqlite::params![id, next_order, url, title],
    )
    .map_err(|e| e.to_string())?;
    Ok(Subscription {
        id: id.clone(),
        sort_order: next_order,
        url,
        title,
        link: None,
        description: None,
        last_read: None,
        last_item_published: None,
    })
}

pub fn update_subscription(
    db: &AppDb,
    id: &str,
    title: Option<&str>,
    url: Option<&str>,
) -> Result<Subscription, String> {
    let conn = db.synced_conn()?;
    if let Some(url) = url {
        conn.execute("UPDATE subscriptions SET url = ?1 WHERE id = ?2", rusqlite::params![url, id])
            .map_err(|e| e.to_string())?;
    }
    if let Some(title) = title {
        conn.execute("UPDATE subscriptions SET title = ?1 WHERE id = ?2", rusqlite::params![title, id])
            .map_err(|e| e.to_string())?;
    }
    let sub = conn
        .query_row(
            "SELECT id, sort_order, url, title, link, description, last_read, last_item_published FROM subscriptions WHERE id = ?1",
            [id],
            |row| {
                Ok(Subscription {
                    id: row.get(0)?,
                    sort_order: row.get(1)?,
                    url: row.get(2)?,
                    title: row.get(3)?,
                    link: row.get(4)?,
                    description: row.get(5)?,
                    last_read: row.get(6)?,
                    last_item_published: row.get(7)?,
                })
            },
        )
        .map_err(|e| e.to_string())?;
    Ok(sub)
}

pub fn get_subscription_by_id(db: &AppDb, id: &str) -> Result<Option<Subscription>, String> {
    let conn = db.synced_conn()?;
    let mut stmt = conn
        .prepare("SELECT id, sort_order, url, title, link, description, last_read, last_item_published FROM subscriptions WHERE id = ?1")
        .map_err(|e| e.to_string())?;
    let mut rows = stmt.query([id]).map_err(|e| e.to_string())?;
    if let Some(row) = rows.next().map_err(|e| e.to_string())? {
        let sub = Subscription {
            id: row.get(0).map_err(|e| e.to_string())?,
            sort_order: row.get(1).map_err(|e| e.to_string())?,
            url: row.get(2).map_err(|e| e.to_string())?,
            title: row.get(3).map_err(|e| e.to_string())?,
            link: row.get(4).map_err(|e| e.to_string())?,
            description: row.get(5).map_err(|e| e.to_string())?,
            last_read: row.get(6).map_err(|e| e.to_string())?,
            last_item_published: row.get(7).map_err(|e| e.to_string())?,
        };
        return Ok(Some(sub));
    }
    Ok(None)
}

pub fn set_subscription_last_item_published(
    db: &AppDb,
    subscription_id: &str,
    last_item_published: i64,
) -> Result<(), String> {
    let conn = db.synced_conn()?;
    conn.execute(
        "UPDATE subscriptions SET last_item_published = ?1 WHERE id = ?2",
        rusqlite::params![last_item_published, subscription_id],
    )
    .map_err(|e| e.to_string())?;
    Ok(())
}

pub fn set_subscription_title_if_empty(db: &AppDb, subscription_id: &str, title: &str) -> Result<(), String> {
    let conn = db.synced_conn()?;
    conn.execute(
        "UPDATE subscriptions SET title = ?1 WHERE id = ?2 AND (title IS NULL OR title = '')",
        rusqlite::params![title, subscription_id],
    )
    .map_err(|e| e.to_string())?;
    Ok(())
}

pub fn set_subscription_link_and_description(
    db: &AppDb,
    subscription_id: &str,
    link: Option<&str>,
    description: Option<&str>,
) -> Result<(), String> {
    let conn = db.synced_conn()?;
    if let Some(link) = link {
        conn.execute("UPDATE subscriptions SET link = ?1 WHERE id = ?2", rusqlite::params![link, subscription_id])
            .map_err(|e| e.to_string())?;
    }
    if let Some(description) = description {
        conn.execute(
            "UPDATE subscriptions SET description = ?1 WHERE id = ?2",
            rusqlite::params![description, subscription_id],
        )
        .map_err(|e| e.to_string())?;
    }
    Ok(())
}

pub fn delete_subscription(db: &AppDb, id: &str) -> Result<(), String> {
    let local = db.local_conn()?;
    local
        .execute("DELETE FROM article_content WHERE feed_item_id IN (SELECT id FROM feed_items WHERE subscription_id = ?1)", [id])
        .map_err(|e| e.to_string())?;
    local
        .execute("DELETE FROM feed_items WHERE subscription_id = ?1", [id])
        .map_err(|e| e.to_string())?;
    let synced = db.synced_conn()?;
    synced
        .execute("DELETE FROM subscriptions WHERE id = ?1", [id])
        .map_err(|e| e.to_string())?;
    Ok(())
}

fn keyring_get(account: &str) -> Option<String> {
    let entry = Entry::new(KEYRING_SERVICE, account).ok()?;
    entry.get_password().ok()
}

fn keyring_set(account: &str, secret: &str) -> Result<(), String> {
    let entry = Entry::new(KEYRING_SERVICE, account).map_err(|e| e.to_string())?;
    if secret.is_empty() {
        entry.delete_password().map_err(|e| e.to_string())?;
    } else {
        entry.set_password(secret).map_err(|e| e.to_string())?;
    }
    Ok(())
}

/// Read Turso URL and auth token from the OS keychain. If keychain is empty, migrates from
/// remote_config table (if present) and then returns the values.
pub fn get_remote_config(db: &AppDb) -> Result<(Option<String>, Option<String>), String> {
    let url = keyring_get(KEYRING_KEY_URL);
    let auth_token = keyring_get(KEYRING_KEY_AUTH_TOKEN);
    if url.is_some() || auth_token.is_some() {
        return Ok((url, auth_token));
    }
    // One-time migration from DB to keychain
    let conn = db.synced_conn()?;
    let db_url: Option<String> = conn
        .query_row("SELECT value FROM remote_config WHERE key = 'url'", [], |row| row.get(0))
        .optional()
        .map_err(|e| e.to_string())?;
    let db_token: Option<String> = conn
        .query_row("SELECT value FROM remote_config WHERE key = 'auth_token'", [], |row| row.get(0))
        .optional()
        .map_err(|e| e.to_string())?;
    if db_url.is_some() || db_token.is_some() {
        let u = db_url.as_deref().unwrap_or("");
        let t = db_token.as_deref().unwrap_or("");
        keyring_set(KEYRING_KEY_URL, u)?;
        keyring_set(KEYRING_KEY_AUTH_TOKEN, t)?;
        conn.execute("DELETE FROM remote_config WHERE key = 'url' OR key = 'auth_token'", [])
            .map_err(|e| e.to_string())?;
        return Ok((db_url, db_token));
    }
    Ok((None, None))
}

/// Store Turso URL and auth token in the OS keychain. Empty strings remove the entries (sign out).
pub fn set_remote_config(_db: &AppDb, url: &str, auth_token: &str) -> Result<(), String> {
    keyring_set(KEYRING_KEY_URL, url)?;
    keyring_set(KEYRING_KEY_AUTH_TOKEN, auth_token)?;
    Ok(())
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FeedItem {
    pub id: String,
    pub subscription_id: String,
    pub title: String,
    pub link: String,
    pub published_at: Option<i64>,
    pub content: Option<String>,
    pub fetched_at: i64,
}

pub fn get_feed_items(db: &AppDb, subscription_id: &str) -> Result<Vec<FeedItem>, String> {
    let conn = db.local_conn()?;
    let mut stmt = conn
        .prepare(
            "SELECT id, subscription_id, title, link, published_at, content, fetched_at FROM feed_items WHERE subscription_id = ?1 ORDER BY published_at DESC, fetched_at DESC",
        )
        .map_err(|e| e.to_string())?;
    let rows = stmt
        .query_map([subscription_id], |row| {
            Ok(FeedItem {
                id: row.get(0)?,
                subscription_id: row.get(1)?,
                title: row.get(2)?,
                link: row.get(3)?,
                published_at: row.get(4)?,
                content: row.get(5)?,
                fetched_at: row.get(6)?,
            })
        })
        .map_err(|e| e.to_string())?;
    let mut out = Vec::new();
    for row in rows {
        out.push(row.map_err(|e| e.to_string())?);
    }
    Ok(out)
}

pub fn insert_feed_items(db: &AppDb, subscription_id: &str, items: Vec<(String, String, String, Option<i64>, Option<String>)>) -> Result<u32, String> {
    let conn = db.local_conn()?;
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_millis() as i64;
    let mut inserted = 0u32;
    for (id, title, link, published_at, content) in items {
        let content = content.as_deref();
        let r = conn.execute(
            "INSERT OR IGNORE INTO feed_items (id, subscription_id, title, link, published_at, content, fetched_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            rusqlite::params![id, subscription_id, title, link, published_at, content, now],
        );
        if let Ok(n) = r {
            if n > 0 {
                inserted += 1;
            }
        }
    }
    Ok(inserted)
}
