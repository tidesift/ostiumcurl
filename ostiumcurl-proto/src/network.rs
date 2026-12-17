//! Ostium logical service hosts, Arbitrum chain helpers, rate-limit defaults, and protocol
//! timing limits.

use ostiumcurl_types::{ChainId, ids::LEGACY_METADATA_HOST};
use vitrina::View;

/// Response header carrying the per-request correlation identifier (`x-request-id`).
pub const X_REQUEST_ID_HEADER: &str = "x-request-id";

/// Response header carrying the per-IP rate-limit ceiling (`x-ratelimit-limit`).
pub const X_RATELIMIT_LIMIT_HEADER: &str = "x-ratelimit-limit";

/// Response header carrying the remaining per-IP request allowance (`x-ratelimit-remaining`).
pub const X_RATELIMIT_REMAINING_HEADER: &str = "x-ratelimit-remaining";

/// Response header carrying the rate-limit window reset timestamp/seconds (`x-ratelimit-reset`).
pub const X_RATELIMIT_RESET_HEADER: &str = "x-ratelimit-reset";

/// Standard HTTP `retry-after` backoff header emitted on HTTP `429` responses.
pub const RETRY_AFTER_HEADER: &str = "retry-after";

/// Default general Builder REST sliding-window weight budget (`120` requests / 60 s).
pub const DEFAULT_REST_RATE_LIMIT_MAX: u32 = 120;

/// Default general Builder REST sliding-window duration in milliseconds (`60_000` ms).
pub const DEFAULT_REST_RATE_LIMIT_WINDOW_MS: u64 = 60_000;

/// Documented `POST /v1/onboard` per-IP burst rate limit (`10` requests / 10 s).
pub const DEFAULT_ONBOARD_RATE_LIMIT_MAX: u32 = 10;

/// Documented `POST /v1/onboard` sliding-window duration in milliseconds (`10_000` ms).
pub const DEFAULT_ONBOARD_RATE_LIMIT_WINDOW_MS: u64 = 10_000;

/// Documented WebSocket client control message rate limit (`120` messages / socket / minute).
pub const WS_MAX_CLIENT_MESSAGES_PER_MIN: u32 = 120;

/// Documented WebSocket upgrade limit (`60` upgrades / IP / minute).
pub const WS_MAX_UPGRADES_PER_MIN: u32 = 60;

/// Documented per-IP concurrent WebSocket connection limit (`20` per pod).
pub const WS_MAX_CONNECTIONS_PER_IP: u32 = 20;

/// Documented per-pod total WebSocket connection limit (`500`).
pub const WS_MAX_TOTAL_CONNECTIONS: u32 = 500;

/// Minimum allowed `first` page size on paginated Builder REST endpoints (`1`).
pub const MIN_PAGE_FIRST: u32 = 1;

/// Default `first` page size on paginated Builder REST endpoints (`100`).
pub const DEFAULT_PAGE_FIRST: u32 = 100;

/// Maximum allowed `first` page size on paginated Builder REST endpoints (`1_000`).
pub const MAX_PAGE_FIRST: u32 = 1_000;

/// Maximum allowed `skip` offset on paginated Builder REST endpoints (`5_000`).
pub const MAX_PAGE_SKIP: u32 = 5_000;

/// Maximum allowed gasless intent deadline horizon ahead of current time in seconds (`60` s).
pub const MAX_INTENT_DEADLINE_SECS: i64 = 60;

/// Logical Ostium HTTP or WebSocket service host.
#[derive(Debug, Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, View)]
#[view(view = copy, as_str(attrs(inline)), is(attrs(inline)))]
#[non_exhaustive]
pub enum EndpointHost {
  /// Primary Builder REST API (`https://builder.{prod|stage}.bedrock.ostium.io`).
  #[view(str = "builder_rest")]
  BuilderRest,
  /// Live WebSocket price stream (`wss://builder.{prod|stage}.bedrock.ostium.io/v1/prices/stream`).
  #[view(str = "builder_ws")]
  BuilderWs,
  /// Legacy read-only metadata backend (`https://metadata-backend.ostium.io`).
  #[view(str = "legacy_metadata")]
  LegacyMetadata,
}

impl EndpointHost {
  /// Returns `true` if this host uses a WebSocket scheme (`ws://` / `wss://`).
  #[inline]
  pub const fn is_websocket(self) -> bool {
    matches!(self, Self::BuilderWs)
  }

  /// Returns the canonical official base URL for `chain_id`.
  #[inline]
  pub const fn default_url(self, chain_id: ChainId) -> &'static str {
    match self {
      Self::BuilderRest => chain_id.builder_host(),
      Self::BuilderWs => chain_id.ws_price_stream_url(),
      Self::LegacyMetadata => LEGACY_METADATA_HOST,
    }
  }
}

impl core::fmt::Display for EndpointHost {
  #[inline]
  fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
    f.write_str(self.as_str())
  }
}
