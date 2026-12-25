use sqlx::{query, query_as, query_scalar, PgPool};
use time::{Duration, OffsetDateTime};

use crate::{
    error::AppError,
    integrations::favicon::{fetch_favicon_document, RemoteDocumentFetcher},
    shared::transaction::database_error,
};

const SHORTEST_PAUSE: Duration = Duration::minutes(10);
const LONGEST_PAUSE: Duration = Duration::days(7);
const RENEWED_AFTER: Duration = Duration::days(30);
const RENEWED_AT_ONCE: i64 = 200;

#[derive(Debug, Clone)]
pub(crate) struct FaviconImage {
    pub data: Vec<u8>,
    pub content_type: String,
}

#[derive(Debug, sqlx::FromRow)]
struct DbFaviconRow {
    image_data: Option<Vec<u8>>,
    content_type: Option<String>,
}

pub(crate) async fn get_fetched_favicon(
    pool: &PgPool,
    domain: &str,
) -> Result<Option<FaviconImage>, AppError> {
    let existing = query_as::<_, DbFaviconRow>(
        "SELECT image_data, content_type FROM favicon WHERE domain = $1 AND status = 'fetched'",
    )
    .bind(domain)
    .fetch_optional(pool)
    .await
    .map_err(|error| database_error(error, "Failed to load favicon"))?;

    let Some(existing) = existing else {
        return Ok(None);
    };
    let Some(data) = existing.image_data else {
        return Ok(None);
    };

    Ok(Some(FaviconImage {
        data,
        content_type: existing
            .content_type
            .unwrap_or_else(|| "image/x-icon".to_string()),
    }))
}

/// Fetches the oldest icons again. Answers how many it tried and how many it got.
pub(crate) async fn renew_old_favicons(
    pool: &PgPool,
    fetcher: &dyn RemoteDocumentFetcher,
) -> Result<(usize, usize), AppError> {
    // One that could not be fetched comes after all the others next time.
    let domains: Vec<String> = query_scalar(
        "SELECT domain FROM favicon WHERE status = 'fetched' AND fetched_at < $1 ORDER BY updated_at LIMIT $2",
    )
    .bind(OffsetDateTime::now_utc() - RENEWED_AFTER)
    .bind(RENEWED_AT_ONCE)
    .fetch_all(pool)
    .await
    .map_err(|error| database_error(error, "Failed to list old favicons"))?;
    let mut renewed = 0;
    for domain in &domains {
        renewed += usize::from(fetch_and_store(pool, fetcher, domain).await?);
    }
    Ok((domains.len(), renewed))
}

/// Fetches an icon that is not stored. After a failure it waits longer each time before the next try.
pub(crate) async fn fetch_and_store_favicon(
    pool: &PgPool,
    fetcher: &dyn RemoteDocumentFetcher,
    domain: &str,
) -> Result<bool, AppError> {
    let failure: Option<(OffsetDateTime, i32)> = query_as(
        "SELECT failed_at, fail_count FROM favicon WHERE domain = $1 AND status = 'failed' AND failed_at IS NOT NULL",
    )
    .bind(domain)
    .fetch_optional(pool)
    .await
    .map_err(|error| database_error(error, "Failed to load favicon refresh state"))?;
    if let Some((failed_at, fail_count)) = failure {
        if failed_at + pause_after(fail_count) > OffsetDateTime::now_utc() {
            return Ok(false);
        }
    }
    fetch_and_store(pool, fetcher, domain).await
}

async fn fetch_and_store(
    pool: &PgPool,
    fetcher: &dyn RemoteDocumentFetcher,
    domain: &str,
) -> Result<bool, AppError> {
    match fetch_favicon_document(fetcher, domain).await {
        Ok(Some(document)) => {
            mark_fetched(pool, domain, &document.data, &document.content_type).await?;
            Ok(true)
        }
        Ok(None) | Err(_) => {
            mark_failed(pool, domain).await?;
            Ok(false)
        }
    }
}

fn pause_after(fail_count: i32) -> Duration {
    let doublings = (fail_count - 1).clamp(0, 10) as u32;
    (SHORTEST_PAUSE * 2_i32.pow(doublings)).min(LONGEST_PAUSE)
}

async fn mark_fetched(
    pool: &PgPool,
    domain: &str,
    data: &[u8],
    content_type: &str,
) -> Result<(), AppError> {
    let now = OffsetDateTime::now_utc();
    query(
        "INSERT INTO favicon (domain, status, image_data, content_type, fetched_at, updated_at) VALUES ($4, 'fetched', $1, $2, $3, $3) ON CONFLICT (domain) DO UPDATE SET status = 'fetched', image_data = EXCLUDED.image_data, content_type = EXCLUDED.content_type, fetched_at = EXCLUDED.fetched_at, failed_at = NULL, fail_count = 0, updated_at = EXCLUDED.updated_at",
    )
    .bind(data)
    .bind(content_type)
    .bind(now)
    .bind(domain)
    .execute(pool)
    .await
    .map_err(|error| database_error(error, "Failed to store fetched favicon"))?;
    Ok(())
}

/// An icon that is stored already stays.
async fn mark_failed(pool: &PgPool, domain: &str) -> Result<(), AppError> {
    let now = OffsetDateTime::now_utc();
    query(
        "INSERT INTO favicon (domain, status, failed_at, fail_count, updated_at) VALUES ($1, 'failed', $2, 1, $2) ON CONFLICT (domain) DO UPDATE SET status = CASE WHEN favicon.status = 'fetched' THEN favicon.status ELSE 'failed' END, failed_at = EXCLUDED.failed_at, fail_count = favicon.fail_count + 1, updated_at = EXCLUDED.updated_at",
    )
    .bind(domain)
    .bind(now)
    .execute(pool)
    .await
    .map_err(|error| database_error(error, "Failed to store favicon fetch failure"))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use super::*;
    use crate::{
        integrations::favicon::{RemoteDocument, RemoteDocumentKind},
        test_support::with_api_test_app,
    };

    /// Every website has this icon, or none.
    struct Website(Mutex<Option<&'static [u8]>>);

    #[async_trait::async_trait]
    impl RemoteDocumentFetcher for Website {
        async fn fetch(
            &self,
            _url: &str,
            kind: RemoteDocumentKind,
        ) -> Result<Option<RemoteDocument>, Box<dyn std::error::Error + Send + Sync>> {
            let icon = self
                .0
                .lock()
                .unwrap()
                .filter(|_| matches!(kind, RemoteDocumentKind::Image));
            Ok(icon.map(|data| RemoteDocument {
                data: data.to_vec(),
                content_type: "image/png".to_owned(),
            }))
        }
    }

    #[tokio::test]
    async fn an_old_icon_is_renewed_and_stays_if_the_website_has_none() {
        with_api_test_app("favicon_renewal", |app| async move {
            let pool = &app.pool;
            let website = Website(Mutex::new(Some(b"old")));
            for domain in ["old.example.com", "new.example.com"] {
                assert!(fetch_and_store_favicon(pool, &website, domain).await.unwrap());
            }
            let grow_old = || {
                query("UPDATE favicon SET fetched_at = now() - interval '31 days' WHERE domain = 'old.example.com'")
                    .execute(pool)
            };
            let icon = async |domain| get_fetched_favicon(pool, domain).await.unwrap().unwrap().data;

            grow_old().await.unwrap();
            *website.0.lock().unwrap() = Some(b"new");
            assert_eq!(renew_old_favicons(pool, &website).await.unwrap(), (1, 1));
            assert_eq!(icon("old.example.com").await, b"new");
            assert_eq!(icon("new.example.com").await, b"old");
            assert_eq!(renew_old_favicons(pool, &website).await.unwrap(), (0, 0));

            grow_old().await.unwrap();
            *website.0.lock().unwrap() = None;
            assert_eq!(renew_old_favicons(pool, &website).await.unwrap(), (1, 0));
            assert_eq!(icon("old.example.com").await, b"new");
        })
        .await;
    }

    #[test]
    fn the_pause_after_a_failure_grows_up_to_a_week() {
        for (fail_count, pause) in [
            (1, Duration::minutes(10)),
            (2, Duration::minutes(20)),
            (10, Duration::minutes(5120)),
            (11, Duration::days(7)),
            (64, Duration::days(7)),
            (i32::MAX, Duration::days(7)),
        ] {
            assert_eq!(pause_after(fail_count), pause, "{fail_count}");
        }
    }
}
