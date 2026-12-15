//! Trading-hours schedule models (`GET /v1/market-hours`).

// `packvec::Utf8Bytes` has immutable `Eq`/`Ord`/`Hash`; its internal `UnsafeCell` is layout-only.
#![allow(clippy::mutable_key_type)]

use std::collections::BTreeMap;

#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};
use vitrina::View;

use crate::{
  ThinVec, Utf8Bytes,
  ids::{MarketKey, PairSymbol, ScheduleId},
};

/// Intraday day-trading session window (`HH:MM` local schedule time, e.g. `"09:31"` to `"15:45"`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(new(attrs(inline)), get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct DayTradingHours {
  /// Window start time in the parent schedule's IANA timezone (for example, `"09:31"`).
  #[view(new(into), get(const = false))]
  from: Utf8Bytes,
  /// Window end time in the parent schedule's IANA timezone (for example, `"15:45"`).
  #[view(new(into), get(const = false))]
  to: Utf8Bytes,
}

/// Trading session calendar referenced by `GET /v1/market-hours` and embedded on
/// [`PriceTickWithSchedule`](crate::rest::prices::PriceTickWithSchedule).
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct Schedule {
  /// Numeric schedule identifier (`1..=15` observed on live mainnet).
  id: ScheduleId,
  /// Present as `Some(true)` for 24/7 continuous markets (such as crypto) with no session calendar.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  always_open: Option<bool>,
  /// IANA timezone name for `opening_hours` and `day_trading_hours` (for example,
  /// `"America/New_York"`, `"Asia/Tokyo"`, `"Asia/Hong_Kong"`).
  #[view(get(const = false))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  timezone: Option<Utf8Bytes>,
  /// Weekly opening-hours clauses in `timezone` (for example, `"Mo-Fr 09:31-15:59"`).
  #[view(get(const = false))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  opening_hours: Option<ThinVec<Utf8Bytes>>,
  /// Optional intraday day-trading window (present on US stock schedules).
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  day_trading_hours: Option<DayTradingHours>,
}

impl Schedule {
  /// Returns `true` if this schedule is marked `alwaysOpen: true`.
  #[inline]
  pub const fn is_always_open(&self) -> bool {
    matches!(self.always_open, Some(true))
  }
}

/// Response returned by `GET /v1/market-hours`.
///
/// Note that `markets` uses **unhyphenated** keys (`"BTCUSD"`, `"EURUSD"`) — the only endpoint in
/// the Builder API with that spelling. Use [`Self::schedule_for_pair`] to look up a schedule using
/// a standard hyphenated [`PairSymbol`] (`"BTC-USD"`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct MarketHoursResponse {
  /// Schedule definitions keyed by numeric [`ScheduleId`] (serialized as string object keys on
  /// JSON wire, e.g. `"1"`, `"15"`).
  #[cfg_attr(feature = "serde", serde(with = "crate::utils::serde::schedules_map"))]
  schedules: BTreeMap<ScheduleId, Schedule>,
  /// Mapping from unhyphenated [`MarketKey`] (`"BTCUSD"`) to [`ScheduleId`].
  markets: BTreeMap<MarketKey, ScheduleId>,
  /// ISO-8601 UTC timestamp of the last calendar refresh.
  #[view(get(const = false))]
  last_updated: Utf8Bytes,
}

impl MarketHoursResponse {
  /// Resolves the [`Schedule`] for a standard hyphenated [`PairSymbol`] (for example, `BTC-USD`).
  #[inline]
  pub fn schedule_for_pair(&self, pair: &PairSymbol) -> Option<&Schedule> {
    let key = pair.to_market_key();
    let schedule_id = self.markets.get(&key)?;
    self.schedules.get(schedule_id)
  }
}
