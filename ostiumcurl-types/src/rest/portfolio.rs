//! Subgraph-backed wallet portfolio read models (`GET /v1/trades`, `GET /v1/limits`, and
//! `GET /v1/orders`).

#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};
use vitrina::View;

use crate::{
  ThinVec, Utf8Bytes,
  decimal::{Decimal, StringU64},
  enums::{CancelReason, OrderAction, RestingLimitType, SubgraphOrderType},
  ids::{AssetSymbol, ChainId, EvmAddress, PairId, TimestampSec, TradeId, TradeSlotIndex, TxHash},
};

/// Subgraph pair reference embedded on [`OpenPosition`], [`RestingOrder`], and [`OrderFill`].
///
/// For renamed markets, the subgraph retains its legacy spelling (for example, `SPX` instead of
/// `US500`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct PairRef {
  /// On-chain `pairIndex` encoded as a decimal string (`"0"`).
  #[cfg_attr(feature = "serde", serde(with = "crate::utils::serde::pair_id_as_str"))]
  id: PairId,
  /// Subgraph base asset symbol.
  from: AssetSymbol,
  /// Subgraph quote asset symbol.
  to: AssetSymbol,
}

/// Active open perpetual position returned by `GET /v1/trades`.
///
/// Nearly all numeric fields are nullable per Ostium's OpenAPI 3.1 schema (`["number", "null"]`)
/// and wrapped in `Option<Decimal>`. Live valuation fields (`markPrice` through `liquidationPrice`)
/// may also be omitted if valuation is unavailable.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct OpenPosition {
  /// Subgraph row identifier.
  #[view(get(const = false))]
  id: Utf8Bytes,
  /// Protocol trade ID to pass when closing or withdrawing collateral (wire key `"tradeID"`).
  #[cfg_attr(feature = "serde", serde(rename = "tradeID"))]
  trade_id: TradeId,
  /// How the position was opened (`"Market"`, `"Limit"`, `"Stop"`).
  trade_type: SubgraphOrderType,
  /// Per-pair slot index encoded as a decimal string (`"3"`).
  #[cfg_attr(
    feature = "serde",
    serde(with = "crate::utils::serde::trade_slot_index_as_str")
  )]
  index: TradeSlotIndex,
  /// Owning trader wallet address.
  trader: EvmAddress,
  /// `true` for long, `false` for short.
  is_buy: bool,
  /// Always `true` on `GET /v1/trades`.
  is_open: bool,
  /// `true` if opened under intraday day-trade margin rules.
  is_day_trade: bool,
  /// Entry price.
  #[cfg_attr(feature = "serde", serde(default))]
  open_price: Option<Decimal>,
  /// Stop-loss price (`0` when unset).
  #[cfg_attr(feature = "serde", serde(default))]
  stop_loss_price: Option<Decimal>,
  /// Take-profit price (`0` when unset).
  #[cfg_attr(feature = "serde", serde(default))]
  take_profit_price: Option<Decimal>,
  /// Posted margin collateral in USDC.
  #[cfg_attr(feature = "serde", serde(default))]
  collateral: Option<Decimal>,
  /// Position notional size in USD (`collateral * leverage`).
  #[cfg_attr(feature = "serde", serde(default))]
  notional_in_usd: Option<Decimal>,
  /// Position size in base asset units.
  #[cfg_attr(feature = "serde", serde(default))]
  notional_in_units: Option<Decimal>,
  /// Position leverage multiple (for example, `10` for 10x).
  #[cfg_attr(feature = "serde", serde(default))]
  leverage: Option<Decimal>,
  /// Total opening fee charged in USDC.
  #[cfg_attr(feature = "serde", serde(default))]
  opening_fee: Option<Decimal>,
  /// Builder address attributed on open (`None` when empty string or absent).
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_evm_address_or_empty"
    )
  )]
  builder: Option<EvmAddress>,
  /// Fee attributed to `builder` in USDC.
  #[cfg_attr(feature = "serde", serde(default))]
  builder_fee: Option<Decimal>,
  /// Non-zero once a close is in flight (quoted unsigned integer string).
  close_initiated: StringU64,
  /// Open timestamp in Unix seconds (quoted decimal string).
  #[cfg_attr(
    feature = "serde",
    serde(with = "crate::utils::serde::timestamp_sec_as_str")
  )]
  timestamp: TimestampSec,
  /// Subgraph pair descriptor.
  pair: PairRef,
  /// Indicative mid price used to value the position.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  mark_price: Option<Decimal>,
  /// Price PnL alone in USDC (capped at `+900%` / `-100%` of collateral).
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  unrealized_pnl: Option<Decimal>,
  /// Funding owed by the position in USDC (positive is a charge).
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  funding_fee: Option<Decimal>,
  /// Rollover owed by the position in USDC (positive is a charge).
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  rollover_fee: Option<Decimal>,
  /// `unrealized_pnl - funding_fee - rollover_fee` in USDC.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  net_pnl: Option<Decimal>,
  /// `net_pnl` as a percentage of collateral, floored at `-100%`.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  net_pnl_percent: Option<Decimal>,
  /// `net_pnl` after deducting `opening_fee`.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  net_pnl_after_opening_fee: Option<Decimal>,
  /// `net_pnl_after_opening_fee` as a percentage of collateral (not floored at `-100%`).
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  net_pnl_percent_after_opening_fee: Option<Decimal>,
  /// `collateral + net_pnl` (excluding closing fee and spread).
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  net_value: Option<Decimal>,
  /// Estimated liquidation price (`None` when it cannot be derived).
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  liquidation_price: Option<Decimal>,
}

/// Paginated response returned by `GET /v1/trades`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct TradesResponse {
  /// Queried trader wallet address.
  trader: EvmAddress,
  /// Queried Arbitrum chain (`42161` or `421614`).
  chain_id: ChainId,
  /// Requested page size (`1..=1000`).
  first: u32,
  /// Requested offset (`0..=5000`).
  skip: u32,
  /// Number of positions returned.
  count: u32,
  /// Active open positions.
  #[view(get(const = false))]
  trades: ThinVec<OpenPosition>,
}

/// Resting limit or stop entry order returned by `GET /v1/limits`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct RestingOrder {
  /// Composite subgraph row identifier (for example, `0x..._2_0`).
  #[view(get(const = false))]
  id: Utf8Bytes,
  /// Owning trader wallet address.
  trader: EvmAddress,
  /// Always `true` on `GET /v1/limits`.
  is_active: bool,
  /// `true` to open long, `false` to open short.
  is_buy: bool,
  /// `true` for intraday day-trade margin.
  is_day_trade: bool,
  /// Resting trigger kind (`"LIMIT"` or `"STOP"`).
  limit_type: RestingLimitType,
  /// Trigger price.
  #[cfg_attr(feature = "serde", serde(default))]
  open_price: Option<Decimal>,
  /// Stop-loss price to attach on fill (`0` when unset).
  #[cfg_attr(feature = "serde", serde(default))]
  stop_loss_price: Option<Decimal>,
  /// Take-profit price to attach on fill (`0` when unset).
  #[cfg_attr(feature = "serde", serde(default))]
  take_profit_price: Option<Decimal>,
  /// Margin collateral to post in USDC.
  #[cfg_attr(feature = "serde", serde(default))]
  collateral: Option<Decimal>,
  /// Size to open in USD.
  #[cfg_attr(feature = "serde", serde(default))]
  notional_in_usd: Option<Decimal>,
  /// Size to open in base asset units.
  #[cfg_attr(feature = "serde", serde(default))]
  notional_in_units: Option<Decimal>,
  /// Leverage multiple.
  #[cfg_attr(feature = "serde", serde(default))]
  leverage: Option<Decimal>,
  /// On-chain order identifier once execution is linked (`None` when empty `""` or absent on
  /// active resting orders).
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_string_u64_or_empty"
    )
  )]
  order_id: Option<StringU64>,
  /// Optional subgraph uniqueness key.
  #[view(get(const = false))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  unique_id: Option<Utf8Bytes>,
  /// Optional block number in which the order was placed.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  block: Option<StringU64>,
  /// Optional non-zero marker once execution is in flight.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  execution_started: Option<StringU64>,
  /// Placement timestamp in Unix seconds (quoted decimal string).
  #[cfg_attr(
    feature = "serde",
    serde(with = "crate::utils::serde::timestamp_sec_as_str")
  )]
  initiated_at: TimestampSec,
  /// Last modification timestamp in Unix seconds (quoted decimal string).
  #[cfg_attr(
    feature = "serde",
    serde(with = "crate::utils::serde::timestamp_sec_as_str")
  )]
  updated_at: TimestampSec,
  /// Subgraph pair descriptor.
  pair: PairRef,
}

/// Paginated response returned by `GET /v1/limits`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct LimitsResponse {
  /// Queried trader wallet address.
  trader: EvmAddress,
  /// Queried Arbitrum chain (`42161` or `421614`).
  chain_id: ChainId,
  /// Requested page size (`1..=1000`).
  first: u32,
  /// Requested offset (`0..=5000`).
  skip: u32,
  /// Number of resting orders returned.
  count: u32,
  /// Active resting limit/stop orders.
  #[view(get(const = false))]
  limits: ThinVec<RestingOrder>,
}

/// Historical order fill or cancellation record returned by `GET /v1/orders`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct OrderFill {
  /// Subgraph row identifier.
  #[view(get(const = false))]
  id: Utf8Bytes,
  /// Owning trader wallet address.
  trader: EvmAddress,
  /// Trade identifier this fill belongs to (wire key `"tradeID"`).
  #[cfg_attr(feature = "serde", serde(rename = "tradeID"))]
  trade_id: TradeId,
  /// Originating resting limit ID (wire key `"limitID"`; empty string `""` or `"0"` on market
  /// orders).
  #[view(get(const = false))]
  #[cfg_attr(
    feature = "serde",
    serde(rename = "limitID", default, skip_serializing_if = "Option::is_none")
  )]
  limit_id: Option<Utf8Bytes>,
  /// `true` for long, `false` for short.
  is_buy: bool,
  /// Always `false` on settled `GET /v1/orders` rows.
  is_pending: bool,
  /// `true` if this record is a cancellation rather than an executed fill.
  is_cancelled: bool,
  /// Optional intraday day-trade indicator.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  is_day_trade: Option<bool>,
  /// Order type (`"Market"`, `"Limit"`, or `"REMOVE_COLLATERAL"`).
  order_type: SubgraphOrderType,
  /// Order action (`"Open"`, `"Close"`, `"TakeProfit"`, `"StopLoss"`, `"Liquidation"`,
  /// `"RemoveCollateral"`, `"CloseDayTrade"`).
  order_action: OrderAction,
  /// Cancellation reason (`Some(CancelReason::None)` or `None` for empty `""` on executed fills).
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_cancel_reason_or_empty"
    )
  )]
  cancel_reason: Option<CancelReason>,
  /// Fill price before impact.
  #[cfg_attr(feature = "serde", serde(default))]
  price: Option<Decimal>,
  /// Fill price after dynamic price impact.
  #[cfg_attr(feature = "serde", serde(default))]
  price_after_impact: Option<Decimal>,
  /// Price impact percentage relative to mid.
  #[cfg_attr(feature = "serde", serde(default))]
  price_impact_p: Option<Decimal>,
  /// Margin collateral involved in USDC.
  #[cfg_attr(feature = "serde", serde(default))]
  collateral: Option<Decimal>,
  /// Size in USD.
  #[cfg_attr(feature = "serde", serde(default))]
  notional_in_usd: Option<Decimal>,
  /// Size in base asset units.
  #[cfg_attr(feature = "serde", serde(default))]
  notional_in_units: Option<Decimal>,
  /// Leverage multiple.
  #[cfg_attr(feature = "serde", serde(default))]
  leverage: Option<Decimal>,
  /// Portion of position closed (`50` = half, `100` = full).
  #[cfg_attr(feature = "serde", serde(default))]
  close_percent: Option<Decimal>,
  /// PnL on this fill as a percentage.
  #[cfg_attr(feature = "serde", serde(default))]
  profit_percent: Option<Decimal>,
  /// Total position PnL percentage (`-100` on liquidation).
  #[cfg_attr(feature = "serde", serde(default))]
  total_profit_percent: Option<Decimal>,
  /// USDC sent back to the trader wallet.
  #[cfg_attr(feature = "serde", serde(default))]
  amount_sent_to_trader: Option<Decimal>,
  /// Funding fee settled by this fill in USDC.
  #[cfg_attr(feature = "serde", serde(default))]
  funding_fee: Option<Decimal>,
  /// Rollover fee settled by this fill in USDC.
  #[cfg_attr(feature = "serde", serde(default))]
  rollover_fee: Option<Decimal>,
  /// Closing fee in USDC.
  #[cfg_attr(feature = "serde", serde(default))]
  close_fee: Option<Decimal>,
  /// Liquidation fee paid to the liquidator in USDC.
  #[cfg_attr(feature = "serde", serde(default))]
  liquidation_fee: Option<Decimal>,
  /// Protocol dev fee in USDC.
  #[cfg_attr(feature = "serde", serde(default))]
  dev_fee: Option<Decimal>,
  /// Vault opening fee in USDC.
  #[cfg_attr(feature = "serde", serde(default))]
  vault_fee: Option<Decimal>,
  /// Pull-oracle keeper fee in USDC.
  #[cfg_attr(feature = "serde", serde(default))]
  oracle_fee: Option<Decimal>,
  /// Builder address attributed on the trade (`None` when empty string or absent).
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_evm_address_or_empty"
    )
  )]
  builder: Option<EvmAddress>,
  /// Fee attributed to `builder` in USDC.
  #[cfg_attr(feature = "serde", serde(default))]
  builder_fee: Option<Decimal>,
  /// Submission timestamp in Unix seconds.
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_timestamp_sec_as_str"
    )
  )]
  initiated_at: Option<TimestampSec>,
  /// Submitting Arbitrum transaction hash.
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_tx_hash_or_empty"
    )
  )]
  initiated_tx: Option<TxHash>,
  /// Submitting Arbitrum block number.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  initiated_block: Option<StringU64>,
  /// Settlement timestamp in Unix seconds.
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_timestamp_sec_as_str"
    )
  )]
  executed_at: Option<TimestampSec>,
  /// Settling Arbitrum transaction hash.
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_tx_hash_or_empty"
    )
  )]
  executed_tx: Option<TxHash>,
  /// Settling Arbitrum block number.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  executed_block: Option<StringU64>,
  /// Subgraph pair descriptor.
  pair: PairRef,
}

/// Paginated response returned by `GET /v1/orders`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct OrdersResponse {
  /// Queried trader wallet address.
  trader: EvmAddress,
  /// Queried Arbitrum chain (`42161` or `421614`).
  chain_id: ChainId,
  /// Lower bound timestamp filter in Unix seconds (`0` if unspecified).
  since: TimestampSec,
  /// Requested page size (`1..=1000`).
  first: u32,
  /// Requested offset (`0..=5000`).
  skip: u32,
  /// Optional action filter echoed back when provided.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  order_action: Option<OrderAction>,
  /// Optional cancellation filter echoed back when provided.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  is_cancelled: Option<bool>,
  /// Number of order records returned.
  count: u32,
  /// Settled fills and cancellations.
  #[view(get(const = false))]
  orders: ThinVec<OrderFill>,
}
