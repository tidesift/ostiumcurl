//! Listed trading pair specifications and live open-interest state (`GET /v1/pairs`).

#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};
use vitrina::View;

use crate::{
  ThinVec,
  decimal::{Decimal, SignedStringI64, StringI128, StringU64},
  enums::AssetGroup,
  ids::{AssetSymbol, ChainId, FeedId, PairId, PairSymbol, TimestampSec},
};

/// Asset-class group descriptor attached to [`ListedPair`].
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct PairGroup {
  /// Numeric group identifier encoded as a decimal string on the wire (`"0"`..`"5"`).
  id: StringU64,
  /// Asset class name (`"crypto"`, `"commodities"`, `"forex"`, `"indices"`, `"stocks"`, `"etf"`).
  name: AssetGroup,
}

/// Single listed perpetual market row returned by `GET /v1/pairs`.
///
/// Note two live mainnet wire quirks:
/// - `total_open_limit_orders` is modeled as [`SignedStringI64`] because live mainnet pairs emit
///   negative quoted strings (for example, `"-8835"` on `BTC-USD`).
/// - Numeric market metrics (`maxLeverage`, `lastTradePrice`, `longOIInUnits`, `shortOIInUnits`,
///   `maxOIInUsd`, `volumeInUsd`) are nullable JSON numbers, while raw subgraph accumulator fields
///   (`usageFeeP`, `utilizationThresholdP`, `curRollover`, `lastFundingRate`) are quoted strings.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct ListedPair {
  /// On-chain `pairIndex` encoded as a decimal string on the wire (`"0"` for `BTC-USD`).
  #[cfg_attr(feature = "serde", serde(with = "crate::utils::serde::pair_id_as_str"))]
  id: PairId,
  /// Base asset symbol in the subgraph's spelling.
  from: AssetSymbol,
  /// Quote asset symbol.
  to: AssetSymbol,
  /// Canonical hyphenated symbol used across price and depth endpoints (`BASE-QUOTE`).
  symbol: PairSymbol,
  /// 32-byte Stork or Chainlink oracle feed identifier.
  feed: FeedId,
  /// Asset class group (`stocks`, `crypto`, `forex`, `etf`, `indices`, `commodities`).
  group: PairGroup,
  /// Maximum allowed leverage for this pair (override resolved).
  #[cfg_attr(feature = "serde", serde(default))]
  max_leverage: Option<Decimal>,
  /// Minimum allowed leverage for this pair.
  #[cfg_attr(feature = "serde", serde(default))]
  min_leverage: Option<Decimal>,
  /// Last executed trade price on this pair.
  #[cfg_attr(feature = "serde", serde(default))]
  last_trade_price: Option<Decimal>,
  /// Open long interest in base asset units (wire key `"longOIInUnits"`).
  #[cfg_attr(feature = "serde", serde(rename = "longOIInUnits", default))]
  long_oi_in_units: Option<Decimal>,
  /// Open short interest in base asset units (wire key `"shortOIInUnits"`).
  #[cfg_attr(feature = "serde", serde(rename = "shortOIInUnits", default))]
  short_oi_in_units: Option<Decimal>,
  /// Open-interest ceiling in USD notional (wire key `"maxOIInUsd"`).
  #[cfg_attr(feature = "serde", serde(rename = "maxOIInUsd", default))]
  max_oi_in_usd: Option<Decimal>,
  /// Cumulative traded volume in USD.
  #[cfg_attr(feature = "serde", serde(default))]
  volume_in_usd: Option<Decimal>,
  /// Count of currently open positions (quoted unsigned integer string).
  total_open_trades: StringU64,
  /// Count of resting limit/stop orders (quoted **signed** integer string; negative on live
  /// mainnet pairs).
  total_open_limit_orders: SignedStringI64,
  /// Raw subgraph usage fee parameter (quoted integer string).
  usage_fee_p: StringI128,
  /// Raw subgraph utilization threshold parameter (quoted integer string).
  utilization_threshold_p: StringI128,
  /// Raw subgraph cumulative rollover accumulator (quoted integer string).
  cur_rollover: StringI128,
  /// Raw subgraph last funding rate (quoted signed integer string).
  last_funding_rate: StringI128,
  /// Timestamp of the last funding update in Unix seconds (quoted decimal string).
  #[cfg_attr(
    feature = "serde",
    serde(with = "crate::utils::serde::timestamp_sec_as_str")
  )]
  last_funding_time: TimestampSec,
  /// Timestamp of the last rollover update in Unix seconds (quoted decimal string).
  #[cfg_attr(
    feature = "serde",
    serde(with = "crate::utils::serde::timestamp_sec_as_str")
  )]
  last_rollover_time: TimestampSec,
}

/// Paginated response returned by `GET /v1/pairs`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct PairsResponse {
  /// Target Arbitrum chain (`42161` or `421614`).
  chain_id: ChainId,
  /// Requested page size (`first`).
  first: u32,
  /// Requested row offset (`skip`).
  skip: u32,
  /// Number of rows returned in this page.
  count: u32,
  /// Listed pair records.
  #[view(get(const = false))]
  pairs: ThinVec<ListedPair>,
}
