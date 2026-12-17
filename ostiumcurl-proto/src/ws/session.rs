//! Transport-blind Ostium WebSocket price stream (`WS /v1/prices/stream`) session state machine
//! built on `tidecurl_utils`.

// `packvec::Utf8Bytes` has immutable `Eq`/`Ord`/`Hash`; its internal `UnsafeCell` is layout-only.
#![allow(clippy::mutable_key_type)]

use std::{boxed::Box, collections::VecDeque, string::String, vec::Vec};

use ostiumcurl_types::{
  PairSymbol, ThinVec, Utf8Bytes,
  rest::prices::PricesResponse,
  ws::{
    WsAckFrame, WsClientMessage, WsPriceStreamQuery, WsServerMessage, WsSnapshotFrame, WsTickFrame,
  },
};
use tidecurl_utils::{
  HeartbeatAction, HeartbeatConfig, HeartbeatTracker, JsonCodec, SequenceGap,
  http::trim_ascii_whitespace, utf8_from_string,
};
use vitrina::View;

use crate::{
  error::{DecodeError, EncodeError, WsProtocolError},
  ws::cache::{PriceCache, TickApplyOutcome},
};

/// Outbound transport action emitted by [`WsPriceSession`].
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(is(attrs(inline)))]
#[non_exhaustive]
pub enum WsOutbound {
  /// Send a UTF-8 JSON control text frame (`subscribe` or `unsubscribe`).
  SendText(Utf8Bytes),
  /// Send a WebSocket protocol Ping frame.
  SendPing,
  /// Send a WebSocket protocol Pong frame echoing the server's Ping payload.
  SendPong(Vec<u8>),
  /// Close the current transport socket and reconnect (pong timeout).
  Reconnect,
}

/// Configuration for [`WsPriceSession`].
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, View)]
#[view(
  view = copy,
  new(const, attrs(inline)),
  with(attrs(inline)),
  get(const, attrs(inline))
)]
pub struct WsPriceSessionConfig {
  /// Heartbeat ping/pong idle timeouts.
  #[view(new(init(value = HeartbeatConfig::new())))]
  heartbeat: HeartbeatConfig,
}

impl Default for WsPriceSessionConfig {
  #[inline]
  fn default() -> Self {
    Self::new()
  }
}

/// Inbound protocol event emitted by [`WsPriceSession`].
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(is(attrs(inline)))]
#[non_exhaustive]
pub enum WsPriceEvent {
  /// Transport connected.
  Connected,
  /// Transport disconnected; active pair filter retained for reconnect URL construction.
  Disconnected,
  /// Initial snapshot frame received and applied to the session's [`PriceCache`].
  Snapshot(WsSnapshotFrame),
  /// Incremental tick received and applied to the session's [`PriceCache`].
  Tick(Box<WsTickFrame>),
  /// Per-pair connection-local sequence discontinuity detected (`tick.seq != prev_seq + 1`).
  SequenceGap {
    /// Affected trading pair symbol.
    pair: PairSymbol,
    /// Expected vs. received sequence numbers.
    gap: SequenceGap,
  },
  /// Server slow-client `gap` notice (`{"type": "gap", "dropped": N}`); caller should re-snapshot
  /// via `GET /v1/prices` and feed [`WsPriceSession::apply_rest_snapshot`].
  DroppedTicks {
    /// Number of ticks dropped by the server.
    dropped: u64,
  },
  /// Server acknowledged a client `subscribe` or `unsubscribe` control frame.
  Ack(WsAckFrame),
}

/// Filter mode for [`WsPriceSession`].
///
/// Ostium price streams connect either unfiltered (receiving all pairs, where `unsubscribe` is
/// rejected by the server with `no_filter`) or filtered (`?pairs=...`, which can be widened via
/// `subscribe` and narrowed via `unsubscribe`).
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
enum FilterState {
  Unfiltered,
  Filtered(Vec<PairSymbol>),
}

/// Deterministic, clock-free Sans-I/O session state machine for Ostium `WS /v1/prices/stream`.
///
/// Tracks unfiltered vs. filtered connection semantics, blocks invalid `unsubscribe` frames on
/// unfiltered connections, seeds per-pair sequence trackers from both `snapshot` and first-tick
/// dynamic subscriptions, detects per-pair sequence gaps and server `gap` backpressure drops,
/// and maintains a live [`PriceCache`].
#[derive(Debug, Clone)]
pub struct WsPriceSession {
  config: WsPriceSessionConfig,
  connected: bool,
  heartbeat: HeartbeatTracker,
  filter: FilterState,
  cache: PriceCache,
  outbound: VecDeque<WsOutbound>,
  events: VecDeque<WsPriceEvent>,
}

impl WsPriceSession {
  /// Creates a new disconnected unfiltered [`WsPriceSession`] subscribing to all scheduled pairs.
  #[inline]
  pub const fn unfiltered(config: WsPriceSessionConfig) -> Self {
    Self {
      config,
      connected: false,
      heartbeat: HeartbeatTracker::new(config.heartbeat(), 0),
      filter: FilterState::Unfiltered,
      cache: PriceCache::new(),
      outbound: VecDeque::new(),
      events: VecDeque::new(),
    }
  }

  /// Creates a new disconnected filtered [`WsPriceSession`] targeting an initial list of pairs.
  ///
  /// Passing an empty `pairs` slice yields an unfiltered session (matching Ostium's
  /// `?pairs=` omission semantics).
  pub fn filtered(config: WsPriceSessionConfig, pairs: &[PairSymbol]) -> Self {
    if pairs.is_empty() {
      return Self::unfiltered(config);
    }
    let mut deduped = Vec::with_capacity(pairs.len());
    for pair in pairs {
      if !deduped.iter().any(|existing| existing == pair) {
        deduped.push(pair.clone());
      }
    }
    Self {
      config,
      connected: false,
      heartbeat: HeartbeatTracker::new(config.heartbeat(), 0),
      filter: FilterState::Filtered(deduped),
      cache: PriceCache::new(),
      outbound: VecDeque::new(),
      events: VecDeque::new(),
    }
  }

  /// Returns the active [`WsPriceSessionConfig`].
  #[inline]
  pub const fn config(&self) -> WsPriceSessionConfig {
    self.config
  }

  /// Returns `true` when the transport is marked connected.
  #[inline]
  pub const fn is_connected(&self) -> bool {
    self.connected
  }

  /// Returns `true` if this session is operating in unfiltered (all-pairs) mode.
  #[inline]
  pub const fn is_unfiltered(&self) -> bool {
    matches!(self.filter, FilterState::Unfiltered)
  }

  /// Returns the active pair filter slice when filtered, or `None` when unfiltered.
  #[inline]
  pub fn filtered_pairs(&self) -> Option<&[PairSymbol]> {
    match &self.filter {
      FilterState::Unfiltered => None,
      FilterState::Filtered(pairs) => Some(pairs.as_slice()),
    }
  }

  /// Builds the [`WsPriceStreamQuery`] matching this session's current filter state (useful for
  /// initial connect and reconnect URL construction with [`Endpoints::ws_price_stream_url`](crate::Endpoints::ws_price_stream_url)).
  pub fn connect_query(&self) -> WsPriceStreamQuery {
    match &self.filter {
      FilterState::Unfiltered => WsPriceStreamQuery::all(),
      FilterState::Filtered(pairs) => WsPriceStreamQuery::new(ThinVec::from(pairs.clone())),
    }
  }

  /// Renders the canonical WebSocket path and query string (`/v1/prices/stream[?pairs=...]`).
  #[inline]
  pub fn connect_path_and_query(&self) -> String {
    self.connect_query().path_and_query()
  }

  /// Returns a shared reference to the session's live [`PriceCache`].
  #[inline]
  pub const fn price_cache(&self) -> &PriceCache {
    &self.cache
  }

  /// Returns `true` if a server `gap` or sequence discontinuity flagged a needed `GET /v1/prices`
  /// recovery snapshot.
  #[inline]
  pub const fn resync_needed(&self) -> bool {
    self.cache.resync_needed()
  }

  /// Feeds a `GET /v1/prices` recovery snapshot into the session's [`PriceCache`] and clears
  /// `resync_needed`.
  #[inline]
  pub fn apply_rest_snapshot(&mut self, response: &PricesResponse) {
    self.cache.apply_rest_snapshot(response);
  }

  /// Pops the next outbound transport action, if any.
  #[inline]
  pub fn poll_outbound(&mut self) -> Option<WsOutbound> {
    self.outbound.pop_front()
  }

  /// Pops the next decoded inbound protocol event, if any.
  #[inline]
  pub fn poll_event(&mut self) -> Option<WsPriceEvent> {
    self.events.pop_front()
  }

  /// Notifies the session that the WebSocket transport connected at `now_ms`.
  ///
  /// Because Ostium accepts the desired filter directly in `?pairs=` on the connect URL, no
  /// redundant `subscribe` frame is emitted on connect.
  pub fn on_connected(&mut self, now_ms: u64) {
    self.connected = true;
    self.heartbeat.reset(now_ms);
    self.cache.clear_sequences();
    self.events.push_back(WsPriceEvent::Connected);
  }

  /// Notifies the session that the underlying transport disconnected.
  pub fn on_disconnected(&mut self) {
    if !self.connected {
      return;
    }
    self.connected = false;
    self.cache.clear_sequences();
    self.events.push_back(WsPriceEvent::Disconnected);
  }

  fn enqueue_control<C: JsonCodec>(
    &mut self,
    msg: &WsClientMessage,
    codec: &C,
  ) -> Result<(), WsProtocolError> {
    let bytes = codec.encode_vec(msg).map_err(EncodeError::from)?;
    let text = String::from_utf8(bytes).map_err(|_| {
      DecodeError::InvalidUtf8(Utf8Bytes::from_static("non-UTF-8 WS control frame"))
    })?;
    self
      .outbound
      .push_back(WsOutbound::SendText(utf8_from_string(text)));
    Ok(())
  }

  /// Adds `pairs` to a filtered session and sends a `{"type": "subscribe", "pairs": [...]}`
  /// control frame if connected (returning `true` if a frame was queued).
  ///
  /// On an unfiltered session, all pairs are already streamed, so this returns `Ok(false)` without
  /// issuing a redundant wire frame.
  pub fn subscribe<C: JsonCodec>(
    &mut self,
    pairs: &[PairSymbol],
    codec: &C,
  ) -> Result<bool, WsProtocolError> {
    if pairs.is_empty() {
      return Ok(false);
    }
    let FilterState::Filtered(ref mut active) = self.filter else {
      return Ok(false);
    };
    let mut added = Vec::new();
    for pair in pairs {
      if !active.iter().any(|existing| existing == pair) {
        active.push(pair.clone());
        added.push(pair.clone());
      }
    }
    if added.is_empty() || !self.connected {
      return Ok(false);
    }
    let msg = WsClientMessage::subscribe(ThinVec::from(added));
    self.enqueue_control(&msg, codec)?;
    Ok(true)
  }

  /// Removes `pairs` from a filtered session and sends a `{"type": "unsubscribe", "pairs": [...]}`
  /// control frame if connected (returning `true` if a frame was queued).
  ///
  /// Fails with [`WsProtocolError::UnsubscribeRequiresFilter`] on an unfiltered session because
  /// Ostium rejects `unsubscribe` with `error.code = "no_filter"`.
  pub fn unsubscribe<C: JsonCodec>(
    &mut self,
    pairs: &[PairSymbol],
    codec: &C,
  ) -> Result<bool, WsProtocolError> {
    let FilterState::Filtered(ref mut active) = self.filter else {
      return Err(WsProtocolError::UnsubscribeRequiresFilter);
    };
    if pairs.is_empty() {
      return Ok(false);
    }
    let mut removed = Vec::new();
    for pair in pairs {
      if let Some(pos) = active.iter().position(|existing| existing == pair) {
        active.remove(pos);
        removed.push(pair.clone());
      }
    }
    if removed.is_empty() || !self.connected {
      return Ok(false);
    }
    let msg = WsClientMessage::unsubscribe(ThinVec::from(removed));
    self.enqueue_control(&msg, codec)?;
    Ok(true)
  }

  /// Processes an inbound UTF-8 JSON text frame received at `now_ms`.
  pub fn on_text_frame<C: JsonCodec>(
    &mut self,
    now_ms: u64,
    text: &str,
    codec: &C,
  ) -> Result<(), WsProtocolError> {
    self.heartbeat.on_activity(now_ms);
    let trimmed = trim_ascii_whitespace(text.as_bytes());
    if trimmed.is_empty() {
      return Ok(());
    }
    let frame: WsServerMessage = codec.decode_slice(trimmed).map_err(DecodeError::from)?;
    match frame {
      WsServerMessage::Snapshot(snap) => {
        self.cache.apply_ws_snapshot(&snap);
        self.events.push_back(WsPriceEvent::Snapshot(snap));
      }
      WsServerMessage::Tick(tick) => {
        if let TickApplyOutcome::SequenceGap(gap) = self.cache.apply_ws_tick(&tick) {
          self.events.push_back(WsPriceEvent::SequenceGap {
            pair: tick.data().pair().clone(),
            gap,
          });
        }
        self.events.push_back(WsPriceEvent::Tick(tick));
      }
      WsServerMessage::Gap(gap) => {
        self.cache.mark_gap();
        self.events.push_back(WsPriceEvent::DroppedTicks {
          dropped: gap.dropped(),
        });
      }
      WsServerMessage::Ack(ack) => {
        self.events.push_back(WsPriceEvent::Ack(ack));
      }
      WsServerMessage::Error(err) => {
        return Err(WsProtocolError::ServerError(err));
      }
      _ => {}
    }
    Ok(())
  }

  /// Processes an inbound WebSocket Ping frame at `now_ms`, queuing a matching Pong reply.
  pub fn on_ping(&mut self, now_ms: u64, payload: &[u8]) {
    self.heartbeat.on_activity(now_ms);
    self
      .outbound
      .push_back(WsOutbound::SendPong(payload.to_vec()));
  }

  /// Processes an inbound WebSocket Pong frame at `now_ms`.
  #[inline]
  pub fn on_pong(&mut self, now_ms: u64) {
    self.heartbeat.on_activity(now_ms);
  }

  /// Advances heartbeat timers at `now_ms`, queuing `SendPing` or `Reconnect` as needed.
  pub fn on_tick(&mut self, now_ms: u64) {
    if !self.connected {
      return;
    }
    match self.heartbeat.tick(now_ms) {
      HeartbeatAction::None => {}
      HeartbeatAction::SendPing => self.outbound.push_back(WsOutbound::SendPing),
      HeartbeatAction::Reconnect => self.outbound.push_back(WsOutbound::Reconnect),
    }
  }
}
