mod db;
mod feed;

use db::{
    add_feed as db_add_feed, delete_feed_items_for_subscription as db_delete_feed_items,
    delete_subscription_from_subs as db_delete_subscription_from_subs,
    get_feed_items as db_get_feed_items, get_remote_config as db_get_remote_config,
    get_subscription_by_id as db_get_subscription_by_id, get_subscriptions as db_get_subscriptions,
    insert_feed_items as db_insert_feed_items,
    reorder_subscriptions as db_reorder_subscriptions,
    run_subscription_schema_on_conn as db_run_subscription_schema,
    set_remote_config_credentials as db_set_remote_config_credentials,
    set_subscription_last_item_published as db_set_subscription_last_item_published,
    set_subscription_link_and_description as db_set_subscription_link_and_description,
    set_subscription_title_if_empty as db_set_subscription_title_if_empty,
    update_subscription as db_update_subscription, AppDb, Subscription,
};
use std::sync::{Arc, Mutex};
use tauri::Manager;
use tauri::State;

/// Run an async subscription-db operation on a dedicated OS thread with its own runtime,
/// so any libsql Connection/runtime is created and dropped there (avoids tokio panic).
async fn run_subs_in_blocking<F, Fut, R>(arc: Arc<libsql::Database>, f: F) -> Result<R, String>
where
    F: FnOnce(Arc<libsql::Database>) -> Fut + Send + 'static,
    Fut: std::future::Future<Output = Result<R, String>> + Send,
    R: Send + 'static,
{
    let (tx, rx) = std::sync::mpsc::sync_channel(1);
    std::thread::spawn(move || {
        let result = (|| -> Result<R, String> {
            let rt = tauri::async_runtime::TokioRuntime::new().map_err(|e| e.to_string())?;
            rt.block_on(f(arc))
        })();
        let _ = tx.send(result);
    });
    tauri::async_runtime::spawn_blocking(move || {
        rx.recv().map_err(|_| "replica op thread exited without sending".to_string())?
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn get_subscriptions(db: State<'_, Mutex<AppDb>>) -> Result<Vec<Subscription>, String> {
    let arc = {
        let guard = db.lock().map_err(|e| e.to_string())?;
        guard.replica_arc()
    };
    if let Some(arc) = arc {
        run_subs_in_blocking(arc, |arc| async move {
            let conn = arc.connect().map_err(|e| e.to_string())?;
            db_get_subscriptions(&conn).await
        })
        .await
    } else {
        let conn = {
            let guard = db.lock().map_err(|e| e.to_string())?;
            guard.subs_conn()?
        };
        db_get_subscriptions(&conn).await
    }
}

#[tauri::command]
async fn get_subscription(
    db: State<'_, Mutex<AppDb>>,
    id: String,
) -> Result<Option<Subscription>, String> {
    let arc = {
        let guard = db.lock().map_err(|e| e.to_string())?;
        guard.replica_arc()
    };
    if let Some(arc) = arc {
        run_subs_in_blocking(arc, move |arc| async move {
            let conn = arc.connect().map_err(|e| e.to_string())?;
            db_get_subscription_by_id(&conn, &id).await
        })
        .await
    } else {
        let conn = {
            let guard = db.lock().map_err(|e| e.to_string())?;
            guard.subs_conn()?
        };
        db_get_subscription_by_id(&conn, &id).await
    }
}

#[tauri::command]
async fn add_feed(
    db: State<'_, Mutex<AppDb>>,
    url: String,
    title: Option<String>,
) -> Result<Subscription, String> {
    if !is_valid_url(&url) {
        return Err("Invalid URL".to_string());
    }
    let arc = {
        let guard = db.lock().map_err(|e| e.to_string())?;
        guard.replica_arc()
    };
    if let Some(arc) = arc {
        run_subs_in_blocking(arc, move |arc| async move {
            let conn = arc.connect().map_err(|e| e.to_string())?;
            db_add_feed(&conn, url, title).await
        })
        .await
    } else {
        let conn = {
            let guard = db.lock().map_err(|e| e.to_string())?;
            guard.subs_conn()?
        };
        db_add_feed(&conn, url, title).await
    }
}

#[tauri::command]
async fn delete_subscription(db: State<'_, Mutex<AppDb>>, id: String) -> Result<(), String> {
    let (arc, cache_conn) = {
        let guard = db.lock().map_err(|e| e.to_string())?;
        (guard.replica_arc(), guard.cache_conn()?)
    };
    db_delete_feed_items(&cache_conn, &id).await?;
    if let Some(arc) = arc {
        run_subs_in_blocking(arc, move |arc| async move {
            let conn = arc.connect().map_err(|e| e.to_string())?;
            db_delete_subscription_from_subs(&conn, &id).await
        })
        .await
    } else {
        let subs_conn = {
            let guard = db.lock().map_err(|e| e.to_string())?;
            guard.subs_conn()?
        };
        db_delete_subscription_from_subs(&subs_conn, &id).await
    }
}

#[tauri::command]
async fn update_subscription(
    db: State<'_, Mutex<AppDb>>,
    id: String,
    title: Option<String>,
    url: Option<String>,
) -> Result<Subscription, String> {
    if let Some(ref u) = url {
        if !is_valid_url(u) {
            return Err("Invalid URL".to_string());
        }
    }
    let arc = {
        let guard = db.lock().map_err(|e| e.to_string())?;
        guard.replica_arc()
    };
    if let Some(arc) = arc {
        run_subs_in_blocking(arc, move |arc| async move {
            let conn = arc.connect().map_err(|e| e.to_string())?;
            db_update_subscription(&conn, &id, title.as_deref(), url.as_deref()).await
        })
        .await
    } else {
        let conn = {
            let guard = db.lock().map_err(|e| e.to_string())?;
            guard.subs_conn()?
        };
        db_update_subscription(&conn, &id, title.as_deref(), url.as_deref()).await
    }
}

#[tauri::command]
async fn reorder_subscriptions(db: State<'_, Mutex<AppDb>>, ordered_ids: Vec<String>) -> Result<(), String> {
    let arc = {
        let guard = db.lock().map_err(|e| e.to_string())?;
        guard.replica_arc()
    };
    if let Some(arc) = arc {
        run_subs_in_blocking(arc, move |arc| async move {
            let conn = arc.connect().map_err(|e| e.to_string())?;
            db_reorder_subscriptions(&conn, &ordered_ids).await
        })
        .await
    } else {
        let conn = {
            let guard = db.lock().map_err(|e| e.to_string())?;
            guard.subs_conn()?
        };
        db_reorder_subscriptions(&conn, &ordered_ids).await
    }
}

#[tauri::command]
async fn fetch_feed(
    db: State<'_, Mutex<AppDb>>,
    subscription_id: String,
) -> Result<FetchFeedResult, String> {
    let (arc, cache_conn) = {
        let guard = db.lock().map_err(|e| e.to_string())?;
        (guard.replica_arc(), guard.cache_conn()?)
    };
    let sub = if let Some(ref arc) = arc {
        let sid = subscription_id.clone();
        run_subs_in_blocking(arc.clone(), move |arc| async move {
            let conn = arc.connect().map_err(|e| e.to_string())?;
            db_get_subscription_by_id(&conn, &sid).await
        })
        .await?
        .ok_or_else(|| "Subscription not found".to_string())?
    } else {
        let subs_conn = {
            let guard = db.lock().map_err(|e| e.to_string())?;
            guard.subs_conn()?
        };
        db_get_subscription_by_id(&subs_conn, &subscription_id)
            .await?
            .ok_or_else(|| "Subscription not found".to_string())?
    };
    let (feed_title, feed_link, feed_description, entries) =
        feed::fetch_and_parse(&sub.url).await?;
    let latest_ts = entries.iter().filter_map(|(_, _, _, pt, _)| *pt).max();
    let items: Vec<(String, String, String, Option<i64>, Option<String>)> = entries
        .into_iter()
        .map(|(id, title, link, published_at, content)| (id, title, link, published_at, content))
        .collect();
    let inserted = db_insert_feed_items(&cache_conn, &subscription_id, items).await?;
    if let Some(arc) = arc {
        let subscription_id = subscription_id.clone();
        run_subs_in_blocking(arc, move |arc| async move {
            let conn = arc.connect().map_err(|e| e.to_string())?;
            if let Some(ts) = latest_ts {
                db_set_subscription_last_item_published(&conn, &subscription_id, ts).await?;
            }
            if let Some(ref title) = feed_title {
                if !title.is_empty() {
                    db_set_subscription_title_if_empty(&conn, &subscription_id, title).await?;
                }
            }
            db_set_subscription_link_and_description(
                &conn,
                &subscription_id,
                feed_link.as_deref(),
                feed_description.as_deref(),
            )
            .await
        })
        .await?;
    } else {
        let subs_conn = {
            let guard = db.lock().map_err(|e| e.to_string())?;
            guard.subs_conn()?
        };
        if let Some(ts) = latest_ts {
            db_set_subscription_last_item_published(&subs_conn, &subscription_id, ts).await?;
        }
        if let Some(ref title) = feed_title {
            if !title.is_empty() {
                db_set_subscription_title_if_empty(&subs_conn, &subscription_id, title).await?;
            }
        }
        db_set_subscription_link_and_description(
            &subs_conn,
            &subscription_id,
            feed_link.as_deref(),
            feed_description.as_deref(),
        )
        .await?;
    }
    Ok(FetchFeedResult { item_count: inserted })
}

#[derive(serde::Serialize)]
struct FetchFeedResult {
    item_count: u32,
}

#[tauri::command]
async fn get_feed_items(
    db: State<'_, Mutex<AppDb>>,
    subscription_id: String,
) -> Result<Vec<db::FeedItem>, String> {
    let conn = {
        let guard = db.lock().map_err(|e| e.to_string())?;
        guard.cache_conn()?
    };
    db_get_feed_items(&conn, &subscription_id).await
}

#[tauri::command]
fn get_remote_config(_db: State<'_, Mutex<AppDb>>) -> Result<RemoteConfig, String> {
    let (url, auth_token) = db_get_remote_config()?;
    Ok(RemoteConfig { url, auth_token })
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
struct RemoteConfig {
    url: Option<String>,
    auth_token: Option<String>,
}

#[tauri::command]
async fn set_remote_config(
    db: State<'_, Mutex<AppDb>>,
    url: String,
    auth_token: String,
) -> Result<(), String> {
    db_set_remote_config_credentials(&url, &auth_token)?;
    if url.trim().is_empty() && auth_token.trim().is_empty() {
        let old = {
            let guard = db.lock().map_err(|e| e.to_string())?;
            let mut r = guard.replica.lock().map_err(|e| e.to_string())?;
            std::mem::take(&mut *r)
        };
        // Drop replica on a dedicated thread to avoid dropping libsql runtime on async worker
        if old.is_some() {
            std::thread::spawn(move || drop(old));
        }
        return Ok(());
    }
    let (path, url, auth_token) = {
        let guard = db.lock().map_err(|e| e.to_string())?;
        (
            guard.replica_path.to_string_lossy().to_string(),
            url.trim().to_string(),
            auth_token.trim().to_string(),
        )
    };
    // Create replica and run schema on a dedicated thread so no Connection/runtime
    // is created or dropped on the async worker (avoids tokio panic).
    let (tx, rx) = std::sync::mpsc::sync_channel(1);
    std::thread::spawn(move || {
        let result = (|| -> Result<std::sync::Arc<libsql::Database>, String> {
            let rt = tauri::async_runtime::TokioRuntime::new().map_err(|e| e.to_string())?;
            let replica_db = rt
                .block_on(libsql::Builder::new_remote_replica(&path, url, auth_token).build())
                .map_err(|e| e.to_string())?;
            let conn = replica_db.connect().map_err(|e| e.to_string())?;
            rt.block_on(db_run_subscription_schema(&conn))?;
            Ok(std::sync::Arc::new(replica_db))
        })();
        let _ = tx.send(result);
    });
    let replica_arc = tauri::async_runtime::spawn_blocking(move || {
        rx.recv().map_err(|_| "replica init thread exited without sending".to_string())?
    })
    .await
    .map_err(|e| e.to_string())??;
    let guard = db.lock().map_err(|e| e.to_string())?;
    *guard.replica.lock().map_err(|e| e.to_string())? = Some(replica_arc);
    Ok(())
}

#[tauri::command]
async fn sync_subscriptions(db: State<'_, Mutex<AppDb>>) -> Result<(), String> {
    let arc = {
        let guard = db.lock().map_err(|e| e.to_string())?;
        guard.replica_arc()
    };
    if let Some(arc) = arc {
        let (tx, rx) = std::sync::mpsc::sync_channel(1);
        std::thread::spawn(move || {
            let result = (|| -> Result<(), String> {
                let rt = tauri::async_runtime::TokioRuntime::new().map_err(|e| e.to_string())?;
                rt.block_on(async move {
                    arc.sync().await.map_err(|e| e.to_string())?;
                    Ok(())
                })
            })();
            let _ = tx.send(result);
        });
        tauri::async_runtime::spawn_blocking(move || {
            rx.recv().map_err(|_| "sync thread exited without sending".to_string())?
        })
        .await
        .map_err(|e| e.to_string())??;
    }
    Ok(())
}

fn is_valid_url(s: &str) -> bool {
    s.starts_with("http://") || s.starts_with("https://")
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .setup(|app| {
            let path_resolver = app.path();
            let app_data_dir = path_resolver
                .app_data_dir()
                .expect("failed to get app data dir");
            let synced = app_data_dir.join("subscriptions.db");
            let local = app_data_dir.join("local.db");
            let replica_path = app_data_dir.join("subscriptions_replica.db");
            let app_db = tauri::async_runtime::block_on(async {
                db::init_dbs(&synced, &local, &replica_path).await
            })?;
            let (url, auth_token) = db::get_remote_config()?;
            if let (Some(u), Some(t)) = (&url, &auth_token) {
                if !u.is_empty() && !t.is_empty() {
                    let path = replica_path.to_string_lossy().to_string();
                    let u = u.clone();
                    let t = t.clone();
                    let (tx, rx) = std::sync::mpsc::sync_channel(1);
                    std::thread::spawn(move || {
                        let result = (|| -> Result<std::sync::Arc<libsql::Database>, String> {
                            let rt =
                                tauri::async_runtime::TokioRuntime::new().map_err(|e| e.to_string())?;
                            let replica_db = rt
                                .block_on(libsql::Builder::new_remote_replica(&path, u, t).build())
                                .map_err(|e| e.to_string())?;
                            let conn = replica_db.connect().map_err(|e| e.to_string())?;
                            rt.block_on(db::run_subscription_schema_on_conn(&conn))?;
                            Ok(std::sync::Arc::new(replica_db))
                        })();
                        let _ = tx.send(result);
                    });
                    if let Ok(Ok(replica_arc)) = rx.recv() {
                        *app_db.replica.lock().map_err(|e| e.to_string())? = Some(replica_arc);
                    }
                }
            }
            app.manage(Mutex::new(app_db));
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            get_subscriptions,
            get_subscription,
            add_feed,
            delete_subscription,
            update_subscription,
            reorder_subscriptions,
            fetch_feed,
            get_feed_items,
            get_remote_config,
            set_remote_config,
            sync_subscriptions,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
