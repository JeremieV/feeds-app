use feed_rs::parser;
use std::io::Cursor;

/// Fetch feed from URL, parse, return (feed_title, feed_link, feed_description, entries).
pub async fn fetch_and_parse(
    url: &str,
) -> Result<
    (
        Option<String>,
        Option<String>,
        Option<String>,
        Vec<(String, String, String, Option<i64>, Option<String>)>,
    ),
    String,
> {
    let resp = reqwest::get(url).await.map_err(|e| e.to_string())?;
    if !resp.status().is_success() {
        return Err(format!("HTTP {}", resp.status()));
    }
    let body = resp.bytes().await.map_err(|e| e.to_string())?;
    let feed = parser::parse(Cursor::new(body.as_ref())).map_err(|e| e.to_string())?;
    let feed_title = feed.title.map(|t| t.content);
    let feed_link = feed
        .links
        .first()
        .map(|l| l.href.clone());
    let feed_description = feed.description.map(|t| t.content);
    let entries: Vec<_> = feed
        .entries
        .into_iter()
        .map(|e| {
            let id = e.id;
            let title = e
                .title
                .map(|t| t.content)
                .unwrap_or_else(|| String::from("(no title)"));
            let link = e
                .links
                .first()
                .and_then(|l| Some(l.href.clone()))
                .unwrap_or_default();
            let published_at = e
                .published
                .or(e.updated)
                .map(|dt| dt.timestamp_millis());
            let content = e
                .content
                .and_then(|c| c.body)
                .or_else(|| e.summary.map(|s| s.content));
            (id, title, link, published_at, content)
        })
        .collect();
    Ok((feed_title, feed_link, feed_description, entries))
}
