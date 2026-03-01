use keyring::Entry;
use libsql::{params, Connection, Database};
use serde::Serialize;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

const KEYRING_SERVICE: &str = "feeds-turso";
const KEYRING_KEY_URL: &str = "url";
const KEYRING_KEY_AUTH_TOKEN: &str = "auth_token";

pub struct AppDb {
    pub subscriptions_db: Database,
    pub cache_db: Database,
    pub replica: Mutex<Option<Arc<Database>>>,
    pub replica_path: PathBuf,
}

impl AppDb {
    pub fn new(subscriptions_db: Database, cache_db: Database, replica_path: PathBuf) -> Self {
        Self {
            subscriptions_db,
            cache_db,
            replica: Mutex::new(None),
            replica_path,
        }
    }

    /// Returns a clone of the replica Arc if present. Use with run_subs_in_blocking so
    /// connection is created and dropped in a blocking thread (avoids tokio runtime drop panic).
    pub fn replica_arc(&self) -> Option<Arc<Database>> {
        let guard = self.replica.lock().ok()?;
        guard.as_ref().cloned()
    }

    /// Get a connection to the subscriptions source (replica if present, else local).
    /// When replica is present, callers must use run_subs_in_blocking instead so the
    /// connection is not dropped on an async worker.
    pub fn subs_conn(&self) -> Result<Connection, String> {
        let guard = self.replica.lock().map_err(|e| e.to_string())?;
        if let Some(ref db) = *guard {
            db.connect().map_err(|e| e.to_string())
        } else {
            self.subscriptions_db.connect().map_err(|e| e.to_string())
        }
    }

    pub fn cache_conn(&self) -> Result<Connection, String> {
        self.cache_db.connect().map_err(|e| e.to_string())
    }
}

const SUBSCRIPTIONS_SCHEMA: &str = "
    CREATE TABLE IF NOT EXISTS subscriptions (
        id TEXT PRIMARY KEY,
        sort_order INTEGER UNIQUE NOT NULL,
        url TEXT UNIQUE NOT NULL,
        title TEXT NOT NULL DEFAULT '',
        last_read INTEGER,
        last_item_published INTEGER
    );
";
const SUBSCRIPTIONS_ALTER_LINK: &str = "ALTER TABLE subscriptions ADD COLUMN link TEXT";
const SUBSCRIPTIONS_ALTER_DESC: &str = "ALTER TABLE subscriptions ADD COLUMN description TEXT";

const CACHE_SCHEMA: &str = "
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
";

async fn run_subscriptions_migrations(conn: &Connection) -> Result<(), String> {
    conn.execute_batch(SUBSCRIPTIONS_SCHEMA)
        .await
        .map_err(|e| e.to_string())?;
    let _ = conn.execute(SUBSCRIPTIONS_ALTER_LINK, ()).await;
    let _ = conn.execute(SUBSCRIPTIONS_ALTER_DESC, ()).await;
    Ok(())
}

async fn run_cache_migrations(conn: &Connection) -> Result<(), String> {
    conn.execute_batch(CACHE_SCHEMA)
        .await
        .map_err(|e| e.to_string())?;
    Ok(())
}

/// Create and initialize the two local libsql DBs. Call from setup with block_on or in async context.
pub async fn init_dbs(
    synced_path: &Path,
    local_path: &Path,
    replica_path: &Path,
) -> Result<AppDb, String> {
    if let Some(parent) = synced_path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    if let Some(parent) = local_path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    if let Some(parent) = replica_path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }

    let subscriptions_db = libsql::Builder::new_local(
        synced_path.to_string_lossy().as_ref(),
    )
    .build()
    .await
    .map_err(|e| e.to_string())?;
    let cache_db = libsql::Builder::new_local(local_path.to_string_lossy().as_ref())
        .build()
        .await
        .map_err(|e| e.to_string())?;

    let conn_subs = subscriptions_db.connect().map_err(|e| e.to_string())?;
    let conn_cache = cache_db.connect().map_err(|e| e.to_string())?;
    run_subscriptions_migrations(&conn_subs).await?;
    run_cache_migrations(&conn_cache).await?;

    Ok(AppDb::new(
        subscriptions_db,
        cache_db,
        replica_path.to_path_buf(),
    ))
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

pub async fn get_subscriptions(conn: &Connection) -> Result<Vec<Subscription>, String> {
    let mut rows = conn
        .query(
            "SELECT id, sort_order, url, title, link, description, last_read, last_item_published FROM subscriptions ORDER BY sort_order ASC",
            (),
        )
        .await
        .map_err(|e| e.to_string())?;
    let mut out = Vec::new();
    while let Some(row) = rows.next().await.map_err(|e| e.to_string())? {
        out.push(Subscription {
            id: row.get(0).map_err(|e| e.to_string())?,
            sort_order: row.get(1).map_err(|e| e.to_string())?,
            url: row.get(2).map_err(|e| e.to_string())?,
            title: row.get(3).map_err(|e| e.to_string())?,
            link: row.get(4).map_err(|e| e.to_string())?,
            description: row.get(5).map_err(|e| e.to_string())?,
            last_read: row.get(6).map_err(|e| e.to_string())?,
            last_item_published: row.get(7).map_err(|e| e.to_string())?,
        });
    }
    Ok(out)
}

pub async fn add_feed(
    conn: &Connection,
    url: String,
    title: Option<String>,
) -> Result<Subscription, String> {
    let mut rows = conn
        .query("SELECT COALESCE(MAX(sort_order), -1) + 1 FROM subscriptions", ())
        .await
        .map_err(|e| e.to_string())?;
    let next_order: i64 = match rows.next().await.map_err(|e| e.to_string())? {
        Some(row) => row.get(0).map_err(|e| e.to_string())?,
        None => 0,
    };
    let id = uuid::Uuid::new_v4().to_string();
    let title = title.unwrap_or_default();
    conn.execute(
        "INSERT INTO subscriptions (id, sort_order, url, title, link, description, last_read, last_item_published) VALUES (?1, ?2, ?3, ?4, NULL, NULL, NULL, NULL)",
        params![id.clone(), next_order, url.clone(), title.clone()],
    )
    .await
    .map_err(|e| e.to_string())?;
    Ok(Subscription {
        id,
        sort_order: next_order,
        url,
        title,
        link: None,
        description: None,
        last_read: None,
        last_item_published: None,
    })
}

pub async fn update_subscription(
    conn: &Connection,
    id: &str,
    title: Option<&str>,
    url: Option<&str>,
) -> Result<Subscription, String> {
    if let Some(url) = url {
        conn.execute("UPDATE subscriptions SET url = ?1 WHERE id = ?2", params![url, id])
            .await
            .map_err(|e| e.to_string())?;
    }
    if let Some(title) = title {
        conn.execute("UPDATE subscriptions SET title = ?1 WHERE id = ?2", params![title, id])
            .await
            .map_err(|e| e.to_string())?;
    }
    let mut rows = conn
        .query(
            "SELECT id, sort_order, url, title, link, description, last_read, last_item_published FROM subscriptions WHERE id = ?1",
            params![id],
        )
        .await
        .map_err(|e| e.to_string())?;
    let row = rows.next().await.map_err(|e| e.to_string())?.ok_or("subscription not found")?;
    Ok(Subscription {
        id: row.get(0).map_err(|e| e.to_string())?,
        sort_order: row.get(1).map_err(|e| e.to_string())?,
        url: row.get(2).map_err(|e| e.to_string())?,
        title: row.get(3).map_err(|e| e.to_string())?,
        link: row.get(4).map_err(|e| e.to_string())?,
        description: row.get(5).map_err(|e| e.to_string())?,
        last_read: row.get(6).map_err(|e| e.to_string())?,
        last_item_published: row.get(7).map_err(|e| e.to_string())?,
    })
}

pub async fn get_subscription_by_id(
    conn: &Connection,
    id: &str,
) -> Result<Option<Subscription>, String> {
    let mut rows = conn
        .query(
            "SELECT id, sort_order, url, title, link, description, last_read, last_item_published FROM subscriptions WHERE id = ?1",
            params![id],
        )
        .await
        .map_err(|e| e.to_string())?;
    if let Some(row) = rows.next().await.map_err(|e| e.to_string())? {
        return Ok(Some(Subscription {
            id: row.get(0).map_err(|e| e.to_string())?,
            sort_order: row.get(1).map_err(|e| e.to_string())?,
            url: row.get(2).map_err(|e| e.to_string())?,
            title: row.get(3).map_err(|e| e.to_string())?,
            link: row.get(4).map_err(|e| e.to_string())?,
            description: row.get(5).map_err(|e| e.to_string())?,
            last_read: row.get(6).map_err(|e| e.to_string())?,
            last_item_published: row.get(7).map_err(|e| e.to_string())?,
        }));
    }
    Ok(None)
}

pub async fn reorder_subscriptions(conn: &Connection, ordered_ids: &[String]) -> Result<(), String> {
    if ordered_ids.is_empty() {
        return Ok(());
    }
    // Avoid UNIQUE(sort_order) violations: first set all to negative indices, then to 0..n
    for (i, id) in ordered_ids.iter().enumerate() {
        conn.execute(
            "UPDATE subscriptions SET sort_order = ?1 WHERE id = ?2",
            params![-(i as i64) - 1, id.clone()],
        )
        .await
        .map_err(|e| e.to_string())?;
    }
    for (i, id) in ordered_ids.iter().enumerate() {
        conn.execute(
            "UPDATE subscriptions SET sort_order = ?1 WHERE id = ?2",
            params![i as i64, id.clone()],
        )
        .await
        .map_err(|e| e.to_string())?;
    }
    Ok(())
}

pub async fn set_subscription_last_item_published(
    conn: &Connection,
    subscription_id: &str,
    last_item_published: i64,
) -> Result<(), String> {
    conn.execute(
        "UPDATE subscriptions SET last_item_published = ?1 WHERE id = ?2",
        params![last_item_published, subscription_id],
    )
    .await
    .map_err(|e| e.to_string())?;
    Ok(())
}

pub async fn set_subscription_title_if_empty(
    conn: &Connection,
    subscription_id: &str,
    title: &str,
) -> Result<(), String> {
    conn.execute(
        "UPDATE subscriptions SET title = ?1 WHERE id = ?2 AND (title IS NULL OR title = '')",
        params![title, subscription_id],
    )
    .await
    .map_err(|e| e.to_string())?;
    Ok(())
}

pub async fn set_subscription_link_and_description(
    conn: &Connection,
    subscription_id: &str,
    link: Option<&str>,
    description: Option<&str>,
) -> Result<(), String> {
    if let Some(link) = link {
        conn.execute("UPDATE subscriptions SET link = ?1 WHERE id = ?2", params![link, subscription_id])
            .await
            .map_err(|e| e.to_string())?;
    }
    if let Some(description) = description {
        conn.execute(
            "UPDATE subscriptions SET description = ?1 WHERE id = ?2",
            params![description, subscription_id],
        )
        .await
        .map_err(|e| e.to_string())?;
    }
    Ok(())
}

pub async fn delete_subscription_from_subs(conn: &Connection, id: &str) -> Result<(), String> {
    conn.execute("DELETE FROM subscriptions WHERE id = ?1", params![id])
        .await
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

/// Read Turso URL and auth token from the OS keychain.
pub fn get_remote_config() -> Result<(Option<String>, Option<String>), String> {
    let url = keyring_get(KEYRING_KEY_URL);
    let auth_token = keyring_get(KEYRING_KEY_AUTH_TOKEN);
    Ok((url, auth_token))
}

/// Store Turso URL and auth token in the OS keychain. Empty strings remove the entries (sign out).
pub fn set_remote_config_credentials(url: &str, auth_token: &str) -> Result<(), String> {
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

pub async fn get_feed_items(
    conn: &Connection,
    subscription_id: &str,
) -> Result<Vec<FeedItem>, String> {
    let mut rows = conn
        .query(
            "SELECT id, subscription_id, title, link, published_at, content, fetched_at FROM feed_items WHERE subscription_id = ?1 ORDER BY published_at DESC, fetched_at DESC",
            params![subscription_id],
        )
        .await
        .map_err(|e| e.to_string())?;
    let mut out = Vec::new();
    while let Some(row) = rows.next().await.map_err(|e| e.to_string())? {
        out.push(FeedItem {
            id: row.get(0).map_err(|e| e.to_string())?,
            subscription_id: row.get(1).map_err(|e| e.to_string())?,
            title: row.get(2).map_err(|e| e.to_string())?,
            link: row.get(3).map_err(|e| e.to_string())?,
            published_at: row.get(4).map_err(|e| e.to_string())?,
            content: row.get(5).map_err(|e| e.to_string())?,
            fetched_at: row.get(6).map_err(|e| e.to_string())?,
        });
    }
    Ok(out)
}

pub async fn delete_feed_items_for_subscription(
    conn: &Connection,
    subscription_id: &str,
) -> Result<(), String> {
    conn.execute(
        "DELETE FROM article_content WHERE feed_item_id IN (SELECT id FROM feed_items WHERE subscription_id = ?1)",
        params![subscription_id],
    )
    .await
    .map_err(|e| e.to_string())?;
    conn.execute("DELETE FROM feed_items WHERE subscription_id = ?1", params![subscription_id])
        .await
        .map_err(|e| e.to_string())?;
    Ok(())
}

pub async fn insert_feed_items(
    conn: &Connection,
    subscription_id: &str,
    items: Vec<(String, String, String, Option<i64>, Option<String>)>,
) -> Result<u32, String> {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_millis() as i64;
    let mut inserted = 0u32;
    for (id, title, link, published_at, content) in items {
        let content = content.as_deref();
        let n = conn
            .execute(
                "INSERT OR IGNORE INTO feed_items (id, subscription_id, title, link, published_at, content, fetched_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                params![id, subscription_id, title, link, published_at, content, now],
            )
            .await
            .map_err(|e| e.to_string())?;
        if n > 0 {
            inserted += 1;
        }
    }
    Ok(inserted)
}

/// Run subscription schema on a database (e.g. replica after open). Call connect() then pass connection.
pub async fn run_subscription_schema_on_conn(conn: &Connection) -> Result<(), String> {
    run_subscriptions_migrations(conn).await
}
