//! Service and price-feed health status models (`GET /v1/status`).

#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};
use vitrina::View;

use crate::{enums::ServiceHealth, ids::TimestampMs};

/// Price-feed freshness summary embedded inside [`ServiceStatus`].
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct PriceFeedStatus {
  /// Number of pairs with at least one cached live tick.
  pairs: u32,
  /// `true` when the upstream price feed has gone quiet past its freshness window.
  stale: bool,
  /// Unix millisecond timestamp of the most recent tick across all pairs, or `None` if none yet.
  #[cfg_attr(feature = "serde", serde(default))]
  last_tick_at: Option<TimestampMs>,
}

/// Top-level response returned by `GET /v1/status`.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct ServiceStatus {
  /// Aggregate service health (`"ok"` or `"degraded"`).
  status: ServiceHealth,
  /// Price-feed cache summary.
  prices: PriceFeedStatus,
  /// Server wall-clock time in Unix milliseconds.
  time: TimestampMs,
}

impl ServiceStatus {
  /// Returns `true` when `status` is [`ServiceHealth::Ok`] and the price feed is not stale.
  #[inline]
  pub const fn is_healthy(&self) -> bool {
    self.status.is_ok() && !self.prices.stale()
  }
}
