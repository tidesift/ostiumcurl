//! Historical OHLC candlestick request and response models (`POST /v1/ohlc`).

#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};
use vitrina::View;

use crate::{
  ThinVec,
  decimal::Decimal,
  enums::OhlcResolution,
  ids::{AssetSymbol, PairSymbol, TimestampMs, TimestampSec},
};

/// Request body for `POST /v1/ohlc`.
///
/// Range bounds `from_timestamp_seconds` and `to_timestamp_seconds` are encoded in Unix **seconds**
/// ([`TimestampSec`]), whereas returned [`OhlcCandle::time`] entries are in Unix **milliseconds**
/// ([`TimestampMs`]).
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct OhlcRequest {
  /// Trading pair symbol as `BASE-QUOTE` (for example, `BTC-USD` or `FTSE-GBP`).
  pair: PairSymbol,
  /// Inclusive range start in Unix **seconds**.
  from_timestamp_seconds: TimestampSec,
  /// Range end in Unix **seconds**.
  to_timestamp_seconds: TimestampSec,
  /// Candle resolution (`"1"`, `"60"`, `"1D"`, `"1W"`, etc.).
  resolution: OhlcResolution,
}

/// Single OHLC candle returned inside [`OhlcResponse::data`].
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct OhlcCandle {
  /// Base asset symbol.
  from: AssetSymbol,
  /// Quote asset symbol.
  to: AssetSymbol,
  /// Candle open time in Unix **milliseconds**.
  time: TimestampMs,
  /// Opening price.
  open: Decimal,
  /// High price.
  high: Decimal,
  /// Low price.
  low: Decimal,
  /// Closing price.
  close: Decimal,
}

/// Response body returned by `POST /v1/ohlc`.
///
/// Live mainnet responses wrap candles under `"data"` (not `"candles"`) and include `"from"`,
/// `"to"`, nullable `"lastRequestTimestamp"`, and `"cutoffTimestamps"`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct OhlcResponse {
  /// Base asset symbol (present on live mainnet responses; omitted in minimal OpenAPI schema).
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  from: Option<AssetSymbol>,
  /// Quote asset symbol (present on live mainnet responses; omitted in minimal OpenAPI schema).
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  to: Option<AssetSymbol>,
  /// Chronological candle series.
  #[view(get(const = false))]
  data: ThinVec<OhlcCandle>,
  /// Pagination cursor timestamp in Unix seconds, or `None` when inapplicable (`null` on live).
  #[cfg_attr(feature = "serde", serde(default))]
  last_request_timestamp: Option<TimestampSec>,
  /// Market-session cutoff timestamps in Unix seconds (present on live mainnet responses).
  #[view(get(const = false))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "ThinVec::is_empty")
  )]
  cutoff_timestamps: ThinVec<TimestampSec>,
}
