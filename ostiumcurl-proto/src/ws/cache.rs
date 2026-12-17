//! Deterministic Ostium live price cache and per-pair sequence tracker for
//! `WS /v1/prices/stream` and `GET /v1/prices` gap recovery.

// `packvec::Utf8Bytes` has immutable `Eq`/`Ord`/`Hash`; its internal `UnsafeCell` is layout-only.
#![allow(clippy::mutable_key_type)]

use std::collections::BTreeMap;

use ostiumcurl_types::{
  PairSymbol,
  rest::prices::{PriceTick, PricesResponse},
  ws::{WsSnapshotFrame, WsTickFrame},
};
use tidecurl_utils::SequenceGap;
use vitrina::View;

/// Outcome of applying an incremental [`WsTickFrame`] onto [`PriceCache`].
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, View)]
#[view(view = copy, is(attrs(inline)))]
pub enum TickApplyOutcome {
  /// First tick observed for a dynamically subscribed pair (Ostium emits `ack` followed by `tick`
  /// with no fresh `snapshot`); sequence baseline seeded from `tick.seq`.
  SeededFirstTick,
  /// Tick chained contiguously (`tick.seq == prev_seq + 1`) and updated the cached price.
  AppliedContiguous,
  /// Per-pair sequence discontinuity detected (`tick.seq != prev_seq + 1`); price updated and
  /// sequence baseline re-seeded to `tick.seq`, while caller is notified of the gap.
  SequenceGap(SequenceGap),
}

/// Deterministic local cache of live Ostium [`PriceTick`] values and per-pair connection-local
/// sequence numbers.
///
/// Ostium is vault-backed (no CLOB); this cache tracks the latest `bid`/`mid`/`ask`,
/// `is_market_open`, and `is_day_trading_closed` state per [`PairSymbol`].
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct PriceCache {
  prices: BTreeMap<PairSymbol, PriceTick>,
  sequences: BTreeMap<PairSymbol, u64>,
  resync_needed: bool,
}

impl PriceCache {
  /// Creates an empty [`PriceCache`].
  #[inline]
  pub const fn new() -> Self {
    Self {
      prices: BTreeMap::new(),
      sequences: BTreeMap::new(),
      resync_needed: false,
    }
  }

  /// Returns the number of cached trading pairs.
  #[inline]
  pub fn len(&self) -> usize {
    self.prices.len()
  }

  /// Returns `true` if no price ticks have been cached yet.
  #[inline]
  pub fn is_empty(&self) -> bool {
    self.prices.is_empty()
  }

  /// Returns `true` if a server `gap` frame or per-pair sequence jump occurred since the last
  /// snapshot / REST resync.
  #[inline]
  pub const fn resync_needed(&self) -> bool {
    self.resync_needed
  }

  /// Looks up the latest cached [`PriceTick`] for `pair`.
  #[inline]
  pub fn get(&self, pair: &PairSymbol) -> Option<&PriceTick> {
    self.prices.get(pair)
  }

  /// Looks up the latest tracked connection-local sequence number for `pair`.
  #[inline]
  pub fn last_sequence(&self, pair: &PairSymbol) -> Option<u64> {
    self.sequences.get(pair).copied()
  }

  /// Returns a shared reference to the full `pair -> PriceTick` map.
  #[inline]
  pub const fn prices(&self) -> &BTreeMap<PairSymbol, PriceTick> {
    &self.prices
  }

  /// Clears connection-local sequence baselines (called on disconnect or server `gap`).
  #[inline]
  pub fn clear_sequences(&mut self) {
    self.sequences.clear();
  }

  /// Marks this cache as requiring a `GET /v1/prices` re-snapshot and clears stale sequence
  /// baselines (called on a server `{"type": "gap", "dropped": N}` frame).
  #[inline]
  pub fn mark_gap(&mut self) {
    self.sequences.clear();
    self.resync_needed = true;
  }

  /// Clears all cached prices, sequences, and resync flags.
  #[inline]
  pub fn clear(&mut self) {
    self.prices.clear();
    self.sequences.clear();
    self.resync_needed = false;
  }

  /// Applies an initial WebSocket [`WsSnapshotFrame`], seeding both cached prices and per-pair
  /// sequence baselines and clearing `resync_needed`.
  pub fn apply_ws_snapshot(&mut self, snapshot: &WsSnapshotFrame) {
    self.sequences.clear();
    for (pair, &seq) in snapshot.seq() {
      self.sequences.insert(pair.clone(), seq);
    }
    for tick in snapshot.data() {
      self.prices.insert(tick.pair().clone(), tick.clone());
    }
    self.resync_needed = false;
  }

  /// Applies an incremental WebSocket [`WsTickFrame`], seeding the sequence baseline on the first
  /// tick of a dynamically subscribed pair and detecting per-pair sequence discontinuities.
  pub fn apply_ws_tick(&mut self, frame: &WsTickFrame) -> TickApplyOutcome {
    let pair = frame.data().pair().clone();
    let seq = frame.seq();
    self.prices.insert(pair.clone(), frame.data().clone());

    let Some(prev) = self.sequences.insert(pair, seq) else {
      return TickApplyOutcome::SeededFirstTick;
    };
    let expected = prev.saturating_add(1);
    if seq == expected {
      TickApplyOutcome::AppliedContiguous
    } else {
      self.resync_needed = true;
      TickApplyOutcome::SequenceGap(SequenceGap::new(expected, seq))
    }
  }

  /// Applies a REST `GET /v1/prices` recovery snapshot, updating every cached [`PriceTick`] and
  /// clearing `resync_needed`.
  pub fn apply_rest_snapshot(&mut self, response: &PricesResponse) {
    for row in response.prices() {
      self.prices.insert(row.pair().clone(), row.to_price_tick());
    }
    self.resync_needed = false;
  }
}
