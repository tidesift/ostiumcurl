//! Dynamic price-impact quotes and cumulative liquidity ladders (`/v1/depth/{pair}` and
//! `/v1/depth/{pair}/quote`).

#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};
use vitrina::View;

use crate::{
  ThinVec,
  decimal::Decimal,
  ids::{PairSymbol, TimestampMs},
};

/// Unimpacted top-of-book bid and ask prices embedded in [`DepthQuote`] and [`DepthLadder`].
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct TopOfBook {
  /// Best bid price.
  bid: Decimal,
  /// Best ask price.
  ask: Decimal,
}

/// One side (`bid` or `ask`) of a [`DepthQuote`].
///
/// Named by the price a taker receives: `ask` is a taker buy (opening a long or closing a short),
/// and `bid` is a taker sell (opening a short or closing a long). Compare `size_usd` against
/// `available_notional_usd` before treating a quote as executable.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct DepthQuoteSide {
  /// Volume-weighted average fill price for the full requested size, after dynamic price impact.
  price: Decimal,
  /// Price impact in basis points (`1%` = `100` bps) relative to `mid`.
  impact_bps: Decimal,
  /// Remaining open-interest capacity on this side in USD notional.
  available_notional_usd: Decimal,
}

/// Execution price quote for a specific USD notional size (`GET /v1/depth/{pair}/quote`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct DepthQuote {
  /// Trading pair symbol (`BASE-QUOTE`).
  pair: PairSymbol,
  /// Requested trade size in USD notional.
  size_usd: Decimal,
  /// Unimpacted mid price from the live feed.
  mid: Decimal,
  /// Taker-sell quote (opening short / closing long).
  bid: DepthQuoteSide,
  /// Taker-buy quote (opening long / closing short).
  ask: DepthQuoteSide,
  /// Best bid and ask at zero size.
  top_of_book: TopOfBook,
  /// Live oracle feed timestamp of the underlying price in Unix milliseconds.
  price_timestamp_ms: TimestampMs,
}

impl DepthQuote {
  /// Returns `true` when `size_usd <= ask.available_notional_usd` (a long of this size fits inside
  /// remaining long OI capacity).
  #[inline]
  pub fn is_ask_executable(&self) -> bool {
    self.size_usd <= self.ask.available_notional_usd()
  }

  /// Returns `true` when `size_usd <= bid.available_notional_usd` (a short of this size fits
  /// inside remaining short OI capacity).
  #[inline]
  pub fn is_bid_executable(&self) -> bool {
    self.size_usd <= self.bid.available_notional_usd()
  }
}

/// Single **cumulative** trade-size rung inside [`DepthLadder`].
///
/// Each level prices a single trade of the full `cum_size_usd` notional (not an increment over
/// previous levels — do not sum levels).
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct DepthLevel {
  /// Cumulative USD notional priced by this rung.
  cum_size_usd: Decimal,
  /// Volume-weighted average fill price for a single trade of `cum_size_usd`.
  cum_avg_price: Decimal,
  /// Price impact in basis points (`1%` = `100` bps).
  impact_bps: Decimal,
}

/// Remaining open-interest capacity per side inside [`DepthLadder`].
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct AvailableNotionalUsd {
  /// Remaining taker-sell (short-opening) notional capacity in USD.
  bid: Decimal,
  /// Remaining taker-buy (long-opening) notional capacity in USD.
  ask: Decimal,
}

/// Raw open-interest breakdown behind [`DepthLadder`].
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct DepthOpenInterest {
  /// Active long open interest in USD.
  long_usd: Decimal,
  /// Active short open interest in USD.
  short_usd: Decimal,
  /// Pair open-interest ceiling in USD.
  cap_usd: Decimal,
}

/// Synthetic cumulative price-impact ladder returned by `GET /v1/depth/{pair}`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct DepthLadder {
  /// Trading pair symbol (`BASE-QUOTE`).
  pair: PairSymbol,
  /// Unimpacted mid price from the live feed.
  mid: Decimal,
  /// Cumulative taker-buy price-impact levels.
  #[view(get(const = false))]
  asks: ThinVec<DepthLevel>,
  /// Cumulative taker-sell price-impact levels.
  #[view(get(const = false))]
  bids: ThinVec<DepthLevel>,
  /// Shared maximum USD notional spanned by both `asks` and `bids`.
  max_notional_usd: Decimal,
  /// Remaining executable open-interest capacity per side.
  available_notional_usd: AvailableNotionalUsd,
  /// Raw open interest and cap in USD.
  open_interest: DepthOpenInterest,
  /// Unimpacted top-of-book bid and ask.
  top_of_book: TopOfBook,
  /// Live oracle feed timestamp of the underlying price in Unix milliseconds.
  price_timestamp_ms: TimestampMs,
}
