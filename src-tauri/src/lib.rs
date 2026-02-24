mod db;
mod feed;

use db::{
    delete_subscription as db_delete_subscription, get_feed_items as db_get_feed_items,
    get_remote_config as db_get_remote_config, get_subscription_by_id as db_get_subscription_by_id,
    get_subscriptions as db_get_subscriptions,
    insert_feed_items, set_remote_config as db_set_remote_config, set_subscription_last_item_published,
    set_subscription_link_and_description, set_subscription_title_if_empty, AppDb, Subscription,
};
use std::sync::Mutex;
use tauri::Manager;
use tauri::State;

#[tauri::command]
fn get_subscriptions(db: State<Mutex<AppDb>>) -> Result<Vec<Subscription>, String> {
    let db = db.lock().map_err(|e| e.to_string())?;
    db_get_subscriptions(&db)
}

#[tauri::command]
fn get_subscription(db: State<Mutex<AppDb>>, id: String) -> Result<Option<Subscription>, String> {
    let db = db.lock().map_err(|e| e.to_string())?;
    db_get_subscription_by_id(&db, &id)
}

#[tauri::command]
fn add_feed(
    db: State<Mutex<AppDb>>,
    url: String,
    title: Option<String>,
) -> Result<Subscription, String> {
    if !is_valid_url(&url) {
        return Err("Invalid URL".to_string());
    }
    let db = db.lock().map_err(|e| e.to_string())?;
    db::add_feed(&db, url, title)
}

#[tauri::command]
fn delete_subscription(db: State<Mutex<AppDb>>, id: String) -> Result<(), String> {
    let db = db.lock().map_err(|e| e.to_string())?;
    db_delete_subscription(&db, &id)
}

#[tauri::command]
fn update_subscription(
    db: State<Mutex<AppDb>>,
    id: String,
    title: Option<String>,
    url: Option<String>,
) -> Result<Subscription, String> {
    if let Some(ref u) = url {
        if !is_valid_url(u) {
            return Err("Invalid URL".to_string());
        }
    }
    let db = db.lock().map_err(|e| e.to_string())?;
    db::update_subscription(&db, &id, title.as_deref(), url.as_deref())
}

#[tauri::command]
fn fetch_feed(db: State<Mutex<AppDb>>, subscription_id: String) -> Result<FetchFeedResult, String> {
    let db = db.lock().map_err(|e| e.to_string())?;
    let sub = db_get_subscription_by_id(&db, &subscription_id)?
        .ok_or_else(|| "Subscription not found".to_string())?;
    let (feed_title, feed_link, feed_description, entries) = feed::fetch_and_parse(&sub.url)?;
    let latest_ts = entries.iter().filter_map(|(_, _, _, pt, _)| *pt).max();
    let items: Vec<(String, String, String, Option<i64>, Option<String>)> = entries
        .into_iter()
        .map(|(id, title, link, published_at, content)| (id, title, link, published_at, content))
        .collect();
    let inserted = insert_feed_items(&db, &subscription_id, items)?;
    if let Some(ts) = latest_ts {
        set_subscription_last_item_published(&db, &subscription_id, ts)?;
    }
    if let Some(ref title) = feed_title {
        if !title.is_empty() {
            set_subscription_title_if_empty(&db, &subscription_id, title)?;
        }
    }
    set_subscription_link_and_description(
        &db,
        &subscription_id,
        feed_link.as_deref(),
        feed_description.as_deref(),
    )?;
    Ok(FetchFeedResult { item_count: inserted })
}

#[derive(serde::Serialize)]
struct FetchFeedResult {
    item_count: u32,
}

#[tauri::command]
fn get_feed_items(
    db: State<Mutex<AppDb>>,
    subscription_id: String,
) -> Result<Vec<db::FeedItem>, String> {
    let db = db.lock().map_err(|e| e.to_string())?;
    db_get_feed_items(&db, &subscription_id)
}

#[tauri::command]
fn get_remote_config(db: State<Mutex<AppDb>>) -> Result<RemoteConfig, String> {
    let db = db.lock().map_err(|e| e.to_string())?;
    let (url, auth_token) = db_get_remote_config(&db)?;
    Ok(RemoteConfig { url, auth_token })
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
struct RemoteConfig {
    url: Option<String>,
    auth_token: Option<String>,
}

#[tauri::command]
fn set_remote_config(
    db: State<Mutex<AppDb>>,
    url: String,
    auth_token: String,
) -> Result<(), String> {
    let db = db.lock().map_err(|e| e.to_string())?;
    db_set_remote_config(&db, &url, &auth_token)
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
            db::init_dbs(&synced, &local)?;
            app.manage(Mutex::new(db::AppDb::new(synced, local)));
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            get_subscriptions,
            get_subscription,
            add_feed,
            delete_subscription,
            update_subscription,
            fetch_feed,
            get_feed_items,
            get_remote_config,
            set_remote_config,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
