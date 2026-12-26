//! Pages that end where an answer would become too large. A query measures the rows first, and then only
//! what fits is loaded.
use sqlx::FromRow;

use crate::error::AppError;

/// An answer has 4 MiB. The rest is for what stands around the rows.
pub(crate) const PAGE_QUERY_BYTES: i64 = 4 * 1024 * 1024 - 16 * 1024;

#[derive(Clone, Debug)]
pub(crate) struct Page<T> {
    pub(crate) rows: Vec<T>,
    pub(crate) has_more: bool,
}

/// A row that fits, or the first one. `candidate_count` also counts the rows that do not.
#[derive(FromRow)]
pub(crate) struct PageWeight {
    id: String,
    position: i64,
    candidate_count: i64,
    cumulative_bytes: i64,
}

/// The IDs of the rows that fit.
pub(crate) fn page_ids(weights: Vec<PageWeight>) -> Result<Page<String>, AppError> {
    if weights
        .first()
        .is_some_and(|first| first.cumulative_bytes > PAGE_QUERY_BYTES)
    {
        return Err(AppError::payload_too_large(
            "A single entry exceeds the response page byte budget.",
        ));
    }
    let has_more = weights
        .last()
        .is_some_and(|last| last.position < last.candidate_count);
    Ok(Page {
        rows: weights.into_iter().map(|weight| weight.id).collect(),
        has_more,
    })
}
