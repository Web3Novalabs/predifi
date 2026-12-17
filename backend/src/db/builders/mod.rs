//! Query builder abstractions and helpers to eliminate duplication patterns.
//!
//! This module provides type-safe, domain-specific builders for common filtering,
//! sorting, and pagination patterns used across the database repository modules.
//!
//! # Design Philosophy
//!
//! Rather than a monolithic QueryBuilder, we provide focused, composable types:
//! - `StatusFilter` — validates and renders pool state values
//! - `SortOrder` — type-safe sort criteria with SQL generation
//! - `CategoryFilter` — optional category binding for WHERE clauses
//! - `PaginationBuilder` — offset-based pagination with rank offset calculation
//!
//! Each builder is opt-in and used by the repository functions that benefit from
//! the abstraction. This keeps queries readable while eliminating boilerplate.
//!
//! # SQL Injection Safety
//!
//! All builders in this module are designed to be safe against SQL injection:
//! - `StatusFilter` and `SortOrder` only ever render fixed, hard-coded string
//!   literals from a closed set of variants. User input is validated against an
//!   allow-list and invalid values fall back to a safe default, so no user
//!   controlled text can ever reach a query.
//! - `CategoryFilter` never renders SQL itself; it only carries an optional
//!   value that callers must bind as a query parameter (e.g. `$N`), never
//!   interpolate into the query string.
//! - `PaginationBuilder` only performs arithmetic on numeric offsets; callers
//!   must still bind `offset`/`limit` as query parameters.

use chrono::{DateTime, Utc};

/// Pool state filter with validation and SQL rendering.
///
/// Validates that the provided state is one of the allowed pool states.
/// If invalid, defaults to `"active"`. This prevents SQL injection and ensures
/// only valid state values reach the database.
///
/// # Examples
///
/// ```rust
/// let filter = StatusFilter::new("active");
/// assert_eq!(filter.to_sql(), "active");
///
/// let filter = StatusFilter::new("invalid");
/// assert_eq!(filter.to_sql(), "active"); // defaults to active
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StatusFilter {
    Active,
    Closed,
    Settled,
}

impl StatusFilter {
    /// Create a StatusFilter from a string, validating against allowed values.
    ///
    /// Invalid strings default to `Active`.
    pub fn new(status: &str) -> Self {
        match status {
            "active" => StatusFilter::Active,
            "closed" => StatusFilter::Closed,
            "settled" => StatusFilter::Settled,
            _ => StatusFilter::Active,
        }
    }

    /// Render this status as a SQL string literal (without quotes).
    ///
    /// The returned value is always one of the fixed literals above, never
    /// user-controlled input, so it is safe to embed in a query.
    pub fn to_sql(&self) -> &'static str {
        match self {
            StatusFilter::Active => "active",
            StatusFilter::Closed => "closed",
            StatusFilter::Settled => "settled",
        }
    }
}

impl std::fmt::Display for StatusFilter {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.to_sql())
    }
}

/// Pool sort order with validation and SQL rendering.
///
/// Provides type-safe sorting criteria to prevent SQL injection via string
/// interpolation. Supports sorting pools by popularity, end time, or creation date,
/// and ranking users by volume, win rate, or streak.
///
/// # Examples
///
/// ```rust
/// let order = SortOrder::Popular;
/// assert_eq!(order.to_sql(), "total_stake DESC");
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SortOrder {
    /// Sort by total stake (descending) — pools with highest stakes first.
    Popular,
    /// Sort by end time (ascending) — pools ending soon first.
    EndingSoon,
    /// Sort by creation date (descending) — newest pools first (default).
    Recent,
    /// Rank users by total betting volume (descending).
    Volume,
    /// Rank users by win rate (descending) — calculated as wins / settled_count.
    WinRate,
    /// Rank users by current win streak (descending).
    Streak,
}

impl SortOrder {
    /// Create a SortOrder from a string, validating against allowed values.
    ///
    /// Invalid strings default to `Recent` (for pools) or `Volume` (for users).
    /// For predictions module (leaderboard), use `from_leaderboard_rank_by`.
    pub fn from_pool_sort_by(sort_by: &str) -> Self {
        match sort_by {
            "popular" => SortOrder::Popular,
            "ending_soon" => SortOrder::EndingSoon,
            _ => SortOrder::Recent,
        }
    }

    /// Create a SortOrder from a leaderboard rank_by parameter.
    pub fn from_leaderboard_rank_by(rank_by: &str) -> Self {
        match rank_by {
            "win_rate" => SortOrder::WinRate,
            "streak" => SortOrder::Streak,
            _ => SortOrder::Volume,
        }
    }

    /// Render this sort order as a SQL ORDER BY clause fragment (without ORDER BY keyword).
    ///
    /// The returned value is always one of the fixed fragments above, never
    /// user-controlled input, so it is safe to embed in a query.
    pub fn to_sql(&self) -> &'static str {
        match self {
            SortOrder::Popular => "total_stake DESC",
            SortOrder::EndingSoon => "end_time ASC",
            SortOrder::Recent => "created_at DESC",
            SortOrder::Volume => "ua.total_volume",
            SortOrder::WinRate => {
                "(CASE WHEN ua.settled_count > 0 THEN ua.wins::FLOAT / ua.settled_count ELSE 0 END)"
            }
            SortOrder::Streak => "COALESCE(sc.current_streak, 0)",
        }
    }
}

impl std::fmt::Display for SortOrder {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.to_sql())
    }
}

/// Optional category filter for WHERE clause binding.
///
/// Eliminates boilerplate `($N::text IS NULL OR category = $N)` patterns by
/// providing a typed representation that can be checked directly in query
/// building code.
///
/// # SQL Injection Safety
///
/// This type intentionally does **not** implement `to_sql` or any rendering
/// method. The contained string is user-controlled and must always be bound as
/// a query parameter (e.g. `$N`), never interpolated into the query text.
///
/// # Examples
///
/// ```rust
/// let filter = CategoryFilter::new(Some("sports"));
/// assert!(filter.is_some());
/// assert_eq!(filter.as_ref(), Some(&"sports".to_string()));
///
/// let filter = CategoryFilter::new(None);
/// assert!(filter.is_none());
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CategoryFilter(pub Option<String>);

impl CategoryFilter {
    /// Create a CategoryFilter from an optional string.
    pub fn new(category: Option<&str>) -> Self {
        CategoryFilter(category.map(|s| s.to_string()))
    }

    /// Check if a category filter is set.
    pub fn is_some(&self) -> bool {
        self.0.is_some()
    }

    /// Check if a category filter is unset (None).
    pub fn is_none(&self) -> bool {
        self.0.is_none()
    }

    /// Get a reference to the category string if set.
    pub fn as_ref(&self) -> Option<&String> {
        self.0.as_ref()
    }

    /// Extract the category string, consuming the filter.
    pub fn into_inner(self) -> Option<String> {
        self.0
    }
}

impl From<Option<&str>> for CategoryFilter {
    fn from(category: Option<&str>) -> Self {
        CategoryFilter::new(category)
    }
}

impl From<Option<String>> for CategoryFilter {
    fn from(category: Option<String>) -> Self {
        CategoryFilter(category)
    }
}

/// Pagination builder for offset-based pagination with rank offset calculation.
///
/// Eliminates boilerplate `offset + i as i64 + 1` rank calculation that appears
/// in multiple leaderboard and ranking functions. Provides a clean API for
/// transforming rows into ranked results.
///
/// # SQL Injection Safety
///
/// This builder only performs arithmetic on numeric offsets. Callers must still
/// bind `offset` and `limit` as query parameters rather than interpolating them.
///
/// # Examples
///
/// ```rust
/// let rows = vec![
///     (1, "Alice"),
///     (2, "Bob"),
///     (3, "Charlie"),
/// ];
/// let pagination = PaginationBuilder::new(offset: 50);
/// let ranked: Vec<(i64, i64, &str)> = pagination.apply_rank(rows);
/// // Results: [(1, 51, "Alice"), (2, 52, "Bob"), (3, 53, "Charlie")]
/// ```
#[derive(Debug, Clone, Copy)]
pub struct PaginationBuilder {
    /// The offset into the full result set (for rank calculation).
    pub offset: i64,
}

impl PaginationBuilder {
    /// Create a pagination builder with the given offset.
    pub fn new(offset: i64) -> Self {
        PaginationBuilder { offset }
    }

    /// Apply rank offset to a vector of items, returning them with calculated ranks.
    ///
    /// This is useful for paginated leaderboards where each page starts at a
    /// different rank. For example, if offset is 50, the first row gets rank 51,
    /// the second gets rank 52, etc.
    ///
    /// # Generic Parameters
    ///
    /// `T` — the row type (typically a struct like `LeaderboardEntry`)
    /// `F` — a function that transforms `(index, row) -> (T, rank)`
    ///
    /// # Examples
    ///
    /// ```rust
    /// let rows = vec!["Alice", "Bob"];
    /// let pagination = PaginationBuilder::new(10);
    /// let with_rank = pagination.apply_rank_fn(rows, |i, name| {
    ///     (name, pagination.rank_for(i))
    /// });
    /// ```
    pub fn apply_rank_fn<T, R, F>(&self, rows: Vec<T>, mut f: F) -> Vec<R>
    where
        F: FnMut(usize, T) -> R,
    {
        rows.into_iter()
            .enumerate()
            .map(|(i, row)| f(i, row))
            .collect()
    }

    /// Calculate the rank for a given zero-based index within the current page.
    ///
    /// Returns `offset + index + 1`, matching the 1-based ranking convention used
    /// by leaderboard queries.
    pub fn rank_for(&self, index: usize) -> i64 {
        self.offset + index as i64 + 1
    }

    /// Apply rank offset to a vector of items, returning `(item, rank)` pairs.
    pub fn apply_rank<T>(&self, rows: Vec<T>) -> Vec<(T, i64)> {
        rows.into_iter()
            .enumerate()
            .map(|(i, row)| (row, self.rank_for(i)))
            .collect()
    }
}

/// Shared helper for building a `LIMIT`/`OFFSET` clause fragment.
///
/// Centralizes the clamping rules used across repository queries so pagination
/// bounds stay consistent (limit clamped to `1..=100`, offset floored at 0).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PageBounds {
    pub limit: i64,
    pub offset: i64,
}

impl PageBounds {
    /// Normalize a raw `(limit, offset)` pair into safe bounds.
    pub fn new(limit: i64, offset: i64) -> Self {
        PageBounds {
            limit: limit.clamp(1, 100),
            offset: offset.max(0),
        }
    }

    /// Build a `PaginationBuilder` for rank calculations from these bounds.
    pub fn pagination(&self) -> PaginationBuilder {
        PaginationBuilder::new(self.offset)
    }
}

/// Time-range filter for queries that accept optional `from`/`to` timestamps.
///
/// Replaces repeated `($N::timestamptz IS NULL OR created_at >= $N)` patterns with
/// a typed representation that repository code can inspect before binding.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TimeRangeFilter {
    pub from: Option<DateTime<Utc>>,
    pub to: Option<DateTime<Utc>>,
}

impl TimeRangeFilter {
    /// Create a time-range filter from optional bounds.
    pub fn new(from: Option<DateTime<Utc>>, to: Option<DateTime<Utc>>) -> Self {
        TimeRangeFilter { from, to }
    }

    /// Returns true when neither bound is set.
    pub fn is_empty(&self) -> bool {
        self.from.is_none() && self.to.is_none()
    }
}
