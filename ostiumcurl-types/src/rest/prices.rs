//! Live price tick models for Builder REST (`/v1/prices`, `/v1/prices/{pair}`), WebSocket
//! (`/v1/prices/stream`), and the legacy metadata backend (`/PricePublish/latest-prices`).

#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};
use vitrina::View;

use crate::{
  ThinVec,
  decimal::Decimal,
  ids::{AssetSymbol, FeedId, PairSymbol, TimestampMs, TimestampSec},
  rest::market_hours::Schedule,
};

/// Live price tick emitted by `WS /v1/prices/stream` (`snapshot.data` and `tick.data`), omitting
/// `schedule`.
///
/// Check [`Self::is_market_open`], [`Self::is_day_trading_closed`], and
/// [`Self::seconds_until_day_trading_toggle`] before submitting orders on RWA markets.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct PriceTick {
  /// 32-byte upstream oracle feed identifier (wire key `"feed_id"`).
  #[cfg_attr(feature = "serde", serde(rename = "feed_id"))]
  feed_id: FeedId,
  /// Canonical hyphenated pair symbol (`BASE-QUOTE`, e.g. `BTC-USD`).
  pair: PairSymbol,
  /// Base asset symbol.
  from: AssetSymbol,
  /// Quote asset symbol.
  to: AssetSymbol,
  /// Best bid price in quote currency.
  bid: Decimal,
  /// Mid price in quote currency.
  mid: Decimal,
  /// Best ask price in quote currency.
  ask: Decimal,
  /// `true` when the underlying market session is currently open.
  is_market_open: bool,
  /// `true` when intraday day-trading is currently closed for this pair.
  is_day_trading_closed: bool,
  /// Seconds until `is_day_trading_closed` flips, or `-1` sentinel when inapplicable / always-open.
  seconds_to_toggle_is_day_trading_closed: i64,
  /// Oracle tick timestamp in Unix seconds.
  timestamp_seconds: TimestampSec,
  /// Optional gatherer grid-slot timestamp in Unix milliseconds (sub-second feeds).
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  timestamp_ms: Option<TimestampMs>,
  /// Optional aggregator finalization wall-clock timestamp in Unix milliseconds.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  generated_ts_ms: Option<TimestampMs>,
}

impl PriceTick {
  /// Returns seconds remaining until `is_day_trading_closed` flips, mapping negative sentinels
  /// (such as `-1`) to `None`.
  #[inline]
  pub const fn seconds_until_day_trading_toggle(&self) -> Option<u64> {
    if self.seconds_to_toggle_is_day_trading_closed < 0 {
      None
    } else {
      Some(self.seconds_to_toggle_is_day_trading_closed as u64)
    }
  }
}

/// Live price tick returned by `GET /v1/prices` and `GET /v1/prices/{pair}`, carrying an optional
/// [`Schedule`] alongside all [`PriceTick`] fields (without `serde(flatten)` so `strict-serde`
/// enforces `deny_unknown_fields` with zero buffering).
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct PriceTickWithSchedule {
  /// 32-byte upstream oracle feed identifier (wire key `"feed_id"`).
  #[cfg_attr(feature = "serde", serde(rename = "feed_id"))]
  feed_id: FeedId,
  /// Canonical hyphenated pair symbol (`BASE-QUOTE`).
  pair: PairSymbol,
  /// Base asset symbol.
  from: AssetSymbol,
  /// Quote asset symbol.
  to: AssetSymbol,
  /// Best bid price in quote currency.
  bid: Decimal,
  /// Mid price in quote currency.
  mid: Decimal,
  /// Best ask price in quote currency.
  ask: Decimal,
  /// `true` when the underlying market session is currently open.
  is_market_open: bool,
  /// `true` when intraday day-trading is currently closed for this pair.
  is_day_trading_closed: bool,
  /// Seconds until `is_day_trading_closed` flips, or `-1` sentinel when inapplicable / always-open.
  seconds_to_toggle_is_day_trading_closed: i64,
  /// Oracle tick timestamp in Unix seconds.
  timestamp_seconds: TimestampSec,
  /// Optional gatherer grid-slot timestamp in Unix milliseconds.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  timestamp_ms: Option<TimestampMs>,
  /// Optional aggregator finalization wall-clock timestamp in Unix milliseconds.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  generated_ts_ms: Option<TimestampMs>,
  /// Trading schedule for this pair when mapped.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  schedule: Option<Schedule>,
}

impl PriceTickWithSchedule {
  /// Returns seconds remaining until `is_day_trading_closed` flips, mapping negative sentinels
  /// (such as `-1`) to `None`.
  #[inline]
  pub const fn seconds_until_day_trading_toggle(&self) -> Option<u64> {
    if self.seconds_to_toggle_is_day_trading_closed < 0 {
      None
    } else {
      Some(self.seconds_to_toggle_is_day_trading_closed as u64)
    }
  }

  /// Drops the optional [`Schedule`] and clones into a schedule-free [`PriceTick`].
  #[inline]
  pub fn to_price_tick(&self) -> PriceTick {
    PriceTick {
      feed_id: self.feed_id,
      pair: self.pair.clone(),
      from: self.from.clone(),
      to: self.to.clone(),
      bid: self.bid,
      mid: self.mid,
      ask: self.ask,
      is_market_open: self.is_market_open,
      is_day_trading_closed: self.is_day_trading_closed,
      seconds_to_toggle_is_day_trading_closed: self.seconds_to_toggle_is_day_trading_closed,
      timestamp_seconds: self.timestamp_seconds,
      timestamp_ms: self.timestamp_ms,
      generated_ts_ms: self.generated_ts_ms,
    }
  }
}

/// Snapshot response returned by `GET /v1/prices`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct PricesResponse {
  /// Latest price ticks across all scheduled pairs.
  #[view(get(const = false))]
  prices: ThinVec<PriceTickWithSchedule>,
  /// `true` when the upstream price feed is lagging.
  stale: bool,
  /// Snapshot generation wall-clock time in Unix milliseconds.
  generated_at: TimestampMs,
}

/// Single-pair snapshot response returned by `GET /v1/prices/{pair}`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct SinglePriceResponse {
  /// Latest price tick for the requested pair.
  price: PriceTickWithSchedule,
  /// `true` when the upstream price feed is lagging.
  stale: bool,
  /// Snapshot generation wall-clock time in Unix milliseconds.
  generated_at: TimestampMs,
}

/// Legacy read-only price tick returned by `https://metadata-backend.ostium.io/PricePublish/latest-prices`
/// and `/PricePublish/latest-price?asset=...`, omitting both `pair` and `schedule`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct LegacyPriceTick {
  /// 32-byte upstream oracle feed identifier (wire key `"feed_id"`).
  #[cfg_attr(feature = "serde", serde(rename = "feed_id"))]
  feed_id: FeedId,
  /// Base asset symbol.
  from: AssetSymbol,
  /// Quote asset symbol.
  to: AssetSymbol,
  /// Best bid price in quote currency.
  bid: Decimal,
  /// Mid price in quote currency.
  mid: Decimal,
  /// Best ask price in quote currency.
  ask: Decimal,
  /// `true` when the underlying market session is currently open.
  is_market_open: bool,
  /// `true` when intraday day-trading is currently closed for this asset.
  is_day_trading_closed: bool,
  /// Seconds until `is_day_trading_closed` flips, or `-1` sentinel when inapplicable / always-open.
  seconds_to_toggle_is_day_trading_closed: i64,
  /// Oracle tick timestamp in Unix seconds.
  timestamp_seconds: TimestampSec,
  /// Optional gatherer grid-slot timestamp in Unix milliseconds.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  timestamp_ms: Option<TimestampMs>,
  /// Optional aggregator finalization wall-clock timestamp in Unix milliseconds.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  generated_ts_ms: Option<TimestampMs>,
}

impl LegacyPriceTick {
  /// Returns seconds remaining until `is_day_trading_closed` flips, mapping negative sentinels
  /// (such as `-1`) to `None`.
  #[inline]
  pub const fn seconds_until_day_trading_toggle(&self) -> Option<u64> {
    if self.seconds_to_toggle_is_day_trading_closed < 0 {
      None
    } else {
      Some(self.seconds_to_toggle_is_day_trading_closed as u64)
    }
  }
}
