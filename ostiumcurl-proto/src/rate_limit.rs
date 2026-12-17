//! Ostium Builder API rate-limit header parsing and deterministic per-bucket sliding-window
//! budgets built on `tidecurl_utils::SlidingWindowBudget`.

use core::time::Duration;

#[cfg(any(feature = "std", feature = "alloc"))]
use ostiumcurl_types::Utf8Bytes;
use tidecurl_utils::parse_retry_after_secs;
#[cfg(any(feature = "std", feature = "alloc"))]
use tidecurl_utils::{SlidingWindowBudget, SlidingWindowConfig};
use vitrina::View;

#[cfg(any(feature = "std", feature = "alloc"))]
use crate::network::X_REQUEST_ID_HEADER;
#[cfg(any(feature = "std", feature = "alloc"))]
use crate::network::{
  DEFAULT_ONBOARD_RATE_LIMIT_MAX, DEFAULT_ONBOARD_RATE_LIMIT_WINDOW_MS,
  DEFAULT_REST_RATE_LIMIT_MAX, DEFAULT_REST_RATE_LIMIT_WINDOW_MS, WS_MAX_CLIENT_MESSAGES_PER_MIN,
};
use crate::network::{
  RETRY_AFTER_HEADER, X_RATELIMIT_LIMIT_HEADER, X_RATELIMIT_REMAINING_HEADER,
  X_RATELIMIT_RESET_HEADER,
};

/// Logical Ostium rate-limit accounting bucket.
#[derive(Debug, Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, View)]
#[view(view = copy, as_str(attrs(inline)), is(attrs(inline)))]
#[non_exhaustive]
pub enum RateLimitBucket {
  /// General Builder REST endpoints (`/v1/status`, `/v1/pairs`, `/v1/prices`, `/v1/depth`,
  /// `/v1/ohlc`, `/v1/trades`, `/v1/limits`, `/v1/orders`, `/v1/subgraph/gn`).
  #[view(str = "general_rest")]
  GeneralRest,
  /// Gasless onboarding (`POST /v1/onboard`, documented ~10 req / 10 s / IP).
  #[view(str = "onboard")]
  Onboard,
  /// WebSocket price stream client control messages (`120` msgs / socket / minute).
  #[view(str = "ws_control")]
  WsControl,
}

impl core::fmt::Display for RateLimitBucket {
  #[inline]
  fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
    f.write_str(self.as_str())
  }
}

/// Parsed Ostium Builder API rate-limit headers (`x-ratelimit-limit`, `x-ratelimit-remaining`,
/// `x-ratelimit-reset`, and `retry-after`).
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, Default, View)]
#[view(view = copy, get(const, attrs(inline)))]
pub struct OstiumRateLimitHeaders {
  /// Optional retry-after backoff duration emitted on HTTP `429` responses.
  retry_after: Option<Duration>,
  /// Optional server-reported window request ceiling (`x-ratelimit-limit`).
  ratelimit_limit: Option<u32>,
  /// Optional server-reported remaining request allowance (`x-ratelimit-remaining`).
  ratelimit_remaining: Option<u32>,
  /// Optional server-reported window reset duration or epoch timestamp in seconds
  /// (`x-ratelimit-reset`).
  ratelimit_reset_secs: Option<u64>,
}

impl OstiumRateLimitHeaders {
  /// Parses Ostium rate-limit headers from any `(name, value)` iterator using ASCII
  /// case-insensitive matching.
  pub fn parse<I, K, V>(headers: I) -> Self
  where
    I: IntoIterator<Item = (K, V)>,
    K: AsRef<str>,
    V: AsRef<str>,
  {
    let mut out = Self::default();
    for (name, value) in headers {
      let key = name.as_ref();
      let val = value.as_ref().trim();
      if key.eq_ignore_ascii_case(RETRY_AFTER_HEADER) {
        out.retry_after = parse_retry_after_secs(val);
      } else if key.eq_ignore_ascii_case(X_RATELIMIT_LIMIT_HEADER) {
        out.ratelimit_limit = val.parse::<u32>().ok();
      } else if key.eq_ignore_ascii_case(X_RATELIMIT_REMAINING_HEADER) {
        out.ratelimit_remaining = val.parse::<u32>().ok();
      } else if key.eq_ignore_ascii_case(X_RATELIMIT_RESET_HEADER) {
        out.ratelimit_reset_secs = val.parse::<u64>().ok();
      }
    }
    out
  }
}

/// Extracts the `x-request-id` correlation header value from any `(name, value)` iterator.
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
pub fn parse_request_id<I, K, V>(headers: I) -> Option<Utf8Bytes>
where
  I: IntoIterator<Item = (K, V)>,
  K: AsRef<str>,
  V: AsRef<str>,
{
  for (name, value) in headers {
    if name.as_ref().eq_ignore_ascii_case(X_REQUEST_ID_HEADER) {
      let trimmed = value.as_ref().trim();
      if !trimmed.is_empty() {
        return Some(Utf8Bytes::copy_from_str(trimmed));
      }
    }
  }
  None
}

/// Deterministic sliding-window request budget for a single Ostium rate-limit bucket.
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RateLimitBudget {
  inner: SlidingWindowBudget,
}

#[cfg(any(feature = "std", feature = "alloc"))]
impl RateLimitBudget {
  /// Creates a [`RateLimitBudget`] with a custom [`SlidingWindowConfig`].
  #[inline]
  pub const fn new(config: SlidingWindowConfig) -> Self {
    Self {
      inner: SlidingWindowBudget::new(config),
    }
  }

  /// Creates the default general Builder REST budget (`120` requests / 60 s).
  #[inline]
  pub const fn rest_default() -> Self {
    Self::new(SlidingWindowConfig::new(
      DEFAULT_REST_RATE_LIMIT_MAX,
      DEFAULT_REST_RATE_LIMIT_WINDOW_MS,
    ))
  }

  /// Creates the documented `POST /v1/onboard` burst budget (`10` requests / 10 s).
  #[inline]
  pub const fn onboard_default() -> Self {
    Self::new(SlidingWindowConfig::new(
      DEFAULT_ONBOARD_RATE_LIMIT_MAX,
      DEFAULT_ONBOARD_RATE_LIMIT_WINDOW_MS,
    ))
  }

  /// Creates the documented WebSocket price stream client control message budget
  /// (`120` messages / 60 s).
  #[inline]
  pub const fn ws_control_default() -> Self {
    Self::new(SlidingWindowConfig::new(
      WS_MAX_CLIENT_MESSAGES_PER_MIN,
      DEFAULT_REST_RATE_LIMIT_WINDOW_MS,
    ))
  }

  /// Returns the active [`SlidingWindowConfig`].
  #[inline]
  pub const fn config(&self) -> SlidingWindowConfig {
    self.inner.config()
  }

  /// Returns the currently used weight within the active window at `now_ms`.
  #[inline]
  pub fn used(&mut self, now_ms: u64) -> u32 {
    self.inner.used(now_ms)
  }

  /// Returns the remaining available weight at `now_ms`.
  #[inline]
  pub fn remaining(&mut self, now_ms: u64) -> u32 {
    self.inner.remaining(now_ms)
  }

  /// Returns `true` if `weight` units can be acquired immediately at `now_ms`.
  #[inline]
  pub fn can_acquire(&mut self, now_ms: u64, weight: u32) -> bool {
    self.inner.can_acquire(now_ms, weight)
  }

  /// Returns `None` if `weight` is immediately available, or `Some(wait)` otherwise.
  #[inline]
  pub fn retry_after(&mut self, now_ms: u64, weight: u32) -> Option<Duration> {
    self.inner.retry_after(now_ms, weight)
  }

  /// Attempts to consume `weight` units at `now_ms`.
  #[inline]
  pub fn try_acquire(&mut self, now_ms: u64, weight: u32) -> Result<(), Duration> {
    self.inner.try_acquire(now_ms, weight)
  }

  /// Reconciles local budget limits and remaining allowance with authoritative Ostium headers at
  /// `now_ms`.
  pub fn sync_from_headers(&mut self, now_ms: u64, headers: &OstiumRateLimitHeaders) {
    if let Some(limit) = headers.ratelimit_limit()
      && limit > 0
    {
      self.inner.set_max_weight(limit);
    }
    if let Some(retry) = headers.retry_after() {
      self.inner.block_for_secs(now_ms, retry.as_secs());
    }
    if let Some(remaining) = headers.ratelimit_remaining() {
      let reset_ms = headers
        .ratelimit_reset_secs()
        .map(|s| s.saturating_mul(1_000));
      self
        .inner
        .reconcile_server_remaining(now_ms, remaining, reset_ms);
    }
  }
}

/// Multi-bucket deterministic Ostium rate-limit tracker covering general REST, `POST /v1/onboard`,
/// and WebSocket client control frames independently.
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RateLimitTracker {
  general_rest: RateLimitBudget,
  onboard: RateLimitBudget,
  ws_control: RateLimitBudget,
}

#[cfg(any(feature = "std", feature = "alloc"))]
impl RateLimitTracker {
  /// Creates a [`RateLimitTracker`] initialized with Ostium's documented limits.
  #[inline]
  pub const fn ostium_default() -> Self {
    Self {
      general_rest: RateLimitBudget::rest_default(),
      onboard: RateLimitBudget::onboard_default(),
      ws_control: RateLimitBudget::ws_control_default(),
    }
  }

  /// Returns a shared reference to the budget for `bucket`.
  #[inline]
  pub const fn bucket(&self, bucket: RateLimitBucket) -> &RateLimitBudget {
    match bucket {
      RateLimitBucket::GeneralRest => &self.general_rest,
      RateLimitBucket::Onboard => &self.onboard,
      RateLimitBucket::WsControl => &self.ws_control,
    }
  }

  /// Returns a mutable reference to the budget for `bucket`.
  #[inline]
  pub const fn bucket_mut(&mut self, bucket: RateLimitBucket) -> &mut RateLimitBudget {
    match bucket {
      RateLimitBucket::GeneralRest => &mut self.general_rest,
      RateLimitBucket::Onboard => &mut self.onboard,
      RateLimitBucket::WsControl => &mut self.ws_control,
    }
  }

  /// Returns remaining available weight in `bucket` at `now_ms`.
  #[inline]
  pub fn remaining(&mut self, bucket: RateLimitBucket, now_ms: u64) -> u32 {
    self.bucket_mut(bucket).remaining(now_ms)
  }

  /// Attempts to consume `weight` units from `bucket` at `now_ms`.
  #[inline]
  pub fn try_acquire(
    &mut self,
    bucket: RateLimitBucket,
    now_ms: u64,
    weight: u32,
  ) -> Result<(), Duration> {
    self.bucket_mut(bucket).try_acquire(now_ms, weight)
  }

  /// Reconciles `bucket` with authoritative response headers at `now_ms`.
  #[inline]
  pub fn sync_from_headers(
    &mut self,
    bucket: RateLimitBucket,
    now_ms: u64,
    headers: &OstiumRateLimitHeaders,
  ) {
    self.bucket_mut(bucket).sync_from_headers(now_ms, headers);
  }
}

#[cfg(any(feature = "std", feature = "alloc"))]
impl Default for RateLimitTracker {
  #[inline]
  fn default() -> Self {
    Self::ostium_default()
  }
}
