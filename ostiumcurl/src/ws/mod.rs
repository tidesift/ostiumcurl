//! Synchronous and asynchronous WebSocket clients for Ostium's `/v1/prices/stream` API built on
//! [`tidecurl_transport`] and [`ostiumcurl_proto::ws`].

use core::time::Duration;
use std::time::Instant;

use ostiumcurl_proto::{
  DecodeError, DefaultJsonCodec, EndpointConfigError, EndpointHost, EndpointOptions, Endpoints,
  JsonCodec, PriceCache, WsOutbound, WsPriceEvent, WsPriceSession, WsPriceSessionConfig,
  WsProtocolError,
};
use ostiumcurl_types::{ChainId, PairSymbol, Utf8Bytes, rest::prices::PricesResponse};
use tidecurl_transport::{
  AsyncWsConnector, AsyncWsTransport, ResolvedWsConnectOptions, SyncWsConnector, SyncWsTransport,
  WsConnectOptions, WsFrame, WsOptionsError,
};
#[cfg(feature = "tokio-tungstenite")]
use tidecurl_transport::{TokioTungsteniteConnector, TokioTungsteniteTransport};
#[cfg(feature = "tungstenite")]
use tidecurl_transport::{TungsteniteConnector, TungsteniteTransport};
use vitrina::View;

/// Error returned by [`SyncWsClient`] and [`AsyncWsClient`].
#[derive(Debug, thiserror::Error, View)]
#[view(is(attrs(inline)))]
#[non_exhaustive]
pub enum WsClientError<E> {
  /// Ostium endpoint configuration validation failed.
  #[error("invalid Ostium endpoint configuration: {0}")]
  EndpointConfig(#[from] EndpointConfigError),

  /// WebSocket connection option validation failed.
  #[error("invalid WebSocket connection options: {0}")]
  Options(#[from] WsOptionsError),

  /// Ostium WebSocket protocol encoding, decoding, filter-mode, or server error.
  #[error("Ostium WebSocket protocol error: {0}")]
  Protocol(#[from] WsProtocolError),

  /// The backing WebSocket transport failed.
  #[error("WebSocket transport failed: {0}")]
  Transport(#[source] E),

  /// A client keepalive Ping went unacknowledged past the configured pong timeout; reconnect.
  #[error("WebSocket heartbeat pong timeout")]
  HeartbeatTimeout,

  /// The WebSocket stream closed cleanly or reached EOF.
  #[error("WebSocket connection closed")]
  Closed,
}

/// Configuration bundle for connecting a [`SyncWsClient`] or [`AsyncWsClient`] to Ostium
/// `WS /v1/prices/stream`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WsClientOptions {
  endpoints: EndpointOptions,
  connect: WsConnectOptions,
  session: WsPriceSessionConfig,
  pairs: Vec<PairSymbol>,
}

impl Default for WsClientOptions {
  #[inline]
  fn default() -> Self {
    Self::mainnet()
  }
}

impl WsClientOptions {
  /// Creates WebSocket client options targeting Arbitrum One mainnet (`42161`) in unfiltered mode.
  #[inline]
  pub fn mainnet() -> Self {
    Self::official(ChainId::ArbitrumOne)
  }

  /// Creates WebSocket client options targeting Arbitrum Sepolia testnet (`421614`) in unfiltered
  /// mode.
  #[inline]
  pub fn testnet() -> Self {
    Self::official(ChainId::ArbitrumSepolia)
  }

  /// Creates WebSocket client options targeting `chain_id` in unfiltered (all-pairs) mode.
  #[inline]
  pub fn official(chain_id: ChainId) -> Self {
    Self {
      endpoints: EndpointOptions::official(chain_id),
      connect: WsConnectOptions::new(EndpointHost::BuilderWs.default_url(chain_id)),
      session: WsPriceSessionConfig::default(),
      pairs: Vec::new(),
    }
  }

  /// Replaces the Ostium endpoint configuration options.
  #[must_use]
  #[inline]
  pub fn with_endpoints(mut self, endpoints: EndpointOptions) -> Self {
    self.endpoints = endpoints;
    self
  }

  /// Replaces the underlying [`WsConnectOptions`] (timeouts, handshake headers, `User-Agent`,
  /// reconnect policy).
  ///
  /// The target URL on `connect` is overwritten during [`resolve`](Self::resolve) with the
  /// resolved Ostium `/v1/prices/stream` URL (including any `?pairs=...` query filter).
  #[must_use]
  #[inline]
  pub fn with_connect_options(mut self, connect: WsConnectOptions) -> Self {
    self.connect = connect;
    self
  }

  /// Replaces the Sans-I/O [`WsPriceSessionConfig`].
  #[must_use]
  #[inline]
  pub const fn with_session_config(mut self, session: WsPriceSessionConfig) -> Self {
    self.session = session;
    self
  }

  /// Replaces the initial `?pairs=...` filter list. Passing an empty iterator selects unfiltered
  /// all-pairs mode.
  #[must_use]
  #[inline]
  pub fn with_pairs(mut self, pairs: impl IntoIterator<Item = PairSymbol>) -> Self {
    self.pairs = pairs.into_iter().collect();
    self
  }

  /// Appends a single [`PairSymbol`] to the initial `?pairs=...` filter list.
  #[must_use]
  #[inline]
  pub fn with_pair(mut self, pair: PairSymbol) -> Self {
    self.pairs.push(pair);
    self
  }

  /// Clears any initial pair filter so the connection subscribes unfiltered to all pairs.
  #[must_use]
  #[inline]
  pub fn unfiltered(mut self) -> Self {
    self.pairs.clear();
    self
  }

  /// Returns the endpoint options.
  #[inline]
  pub const fn endpoints(&self) -> &EndpointOptions {
    &self.endpoints
  }

  /// Returns the base transport connection options.
  #[inline]
  pub const fn connect_options(&self) -> &WsConnectOptions {
    &self.connect
  }

  /// Returns the Sans-I/O session configuration.
  #[inline]
  pub const fn session_config(&self) -> WsPriceSessionConfig {
    self.session
  }

  /// Returns the configured initial pair filter slice (empty means unfiltered).
  #[inline]
  pub fn pairs(&self) -> &[PairSymbol] {
    self.pairs.as_slice()
  }

  /// Returns `true` when no initial pair filter is configured (all-pairs mode).
  #[inline]
  pub fn is_unfiltered(&self) -> bool {
    self.pairs.is_empty()
  }

  /// Validates endpoints and transport connection options and constructs the matching initial
  /// disconnected [`WsPriceSession`].
  pub fn resolve(
    &self,
  ) -> Result<
    (Endpoints, ResolvedWsConnectOptions, WsPriceSession),
    WsClientError<core::convert::Infallible>,
  > {
    resolve_connect_parts(self)
  }
}

fn resolve_connect_parts<E>(
  options: &WsClientOptions,
) -> Result<(Endpoints, ResolvedWsConnectOptions, WsPriceSession), WsClientError<E>> {
  let endpoints = options.endpoints.resolve()?;
  let session = if options.pairs.is_empty() {
    WsPriceSession::unfiltered(options.session)
  } else {
    WsPriceSession::filtered(options.session, &options.pairs)
  };
  let url = endpoints.ws_price_stream_url(&session.connect_query());
  let resolved = options.connect.clone().with_url(url.as_str()).resolve()?;
  Ok((endpoints, resolved, session))
}

fn elapsed_ms(started_at: Instant) -> u64 {
  u64::try_from(started_at.elapsed().as_millis()).unwrap_or(u64::MAX)
}

fn text_from_bytes(bytes: Vec<u8>) -> Result<String, WsProtocolError> {
  String::from_utf8(bytes).map_err(|_| {
    WsProtocolError::from(DecodeError::InvalidUtf8(Utf8Bytes::from_static(
      "non-UTF-8 WebSocket frame",
    )))
  })
}

fn compute_timeout_delay(
  session: &WsPriceSession,
  started_at: Instant,
  last_activity_ms: u64,
  awaiting_pong_since_ms: Option<u64>,
) -> Option<Duration> {
  if !session.is_connected() {
    return None;
  }
  let hb = session.config().heartbeat();
  let deadline_ms = if let Some(sent_at) = awaiting_pong_since_ms {
    sent_at.saturating_add(hb.pong_timeout_ms())
  } else if hb.ping_interval_ms() > 0 {
    last_activity_ms.saturating_add(hb.ping_interval_ms())
  } else {
    return None;
  };
  let now_ms = elapsed_ms(started_at);
  Some(Duration::from_millis(deadline_ms.saturating_sub(now_ms)))
}

/// Synchronous Ostium WebSocket price stream client driving [`WsPriceSession`] over any
/// [`SyncWsTransport`].
#[derive(Debug)]
pub struct SyncWsClient<T> {
  endpoints: Endpoints,
  session: WsPriceSession,
  transport: T,
  started_at: Instant,
  last_activity_ms: u64,
  awaiting_pong_since_ms: Option<u64>,
}

impl<T> SyncWsClient<T> {
  /// Returns the resolved Ostium [`Endpoints`].
  #[inline]
  pub const fn endpoints(&self) -> &Endpoints {
    &self.endpoints
  }

  /// Returns a shared reference to the underlying Sans-I/O [`WsPriceSession`].
  #[inline]
  pub const fn session(&self) -> &WsPriceSession {
    &self.session
  }

  /// Returns a mutable reference to the underlying Sans-I/O [`WsPriceSession`].
  #[inline]
  pub const fn session_mut(&mut self) -> &mut WsPriceSession {
    &mut self.session
  }

  /// Returns a shared reference to the session's live [`PriceCache`].
  #[inline]
  pub const fn price_cache(&self) -> &PriceCache {
    self.session.price_cache()
  }

  /// Returns `true` if a server `gap` or sequence discontinuity flagged a needed `GET /v1/prices`
  /// recovery snapshot.
  #[inline]
  pub const fn resync_needed(&self) -> bool {
    self.session.resync_needed()
  }

  /// Feeds a `GET /v1/prices` recovery snapshot into the session's [`PriceCache`] and clears
  /// [`resync_needed`](Self::resync_needed).
  #[inline]
  pub fn apply_rest_snapshot(&mut self, response: &PricesResponse) {
    self.session.apply_rest_snapshot(response);
  }

  /// Returns a shared reference to the backing WebSocket transport.
  #[inline]
  pub const fn transport(&self) -> &T {
    &self.transport
  }

  /// Returns a mutable reference to the backing WebSocket transport.
  #[inline]
  pub const fn transport_mut(&mut self) -> &mut T {
    &mut self.transport
  }

  /// Consumes this client and returns the backing WebSocket transport.
  #[inline]
  pub fn into_transport(self) -> T {
    self.transport
  }

  /// Returns the duration until the next heartbeat ping or pong-timeout deadline, if any.
  #[inline]
  pub fn next_timeout_delay(&self) -> Option<Duration> {
    compute_timeout_delay(
      &self.session,
      self.started_at,
      self.last_activity_ms,
      self.awaiting_pong_since_ms,
    )
  }

  #[inline]
  fn record_activity(&mut self, now_ms: u64) {
    self.last_activity_ms = now_ms;
    self.awaiting_pong_since_ms = None;
  }
}

impl<T: SyncWsTransport> SyncWsClient<T> {
  /// Establishes a synchronous Ostium `/v1/prices/stream` connection using `connector` and
  /// `options`.
  pub fn connect<C>(
    connector: &C,
    options: &WsClientOptions,
  ) -> Result<Self, WsClientError<T::Error>>
  where
    C: SyncWsConnector<Transport = T>,
  {
    let (endpoints, resolved, mut session) = resolve_connect_parts(options)?;
    let transport = connector
      .connect(&resolved)
      .map_err(WsClientError::Transport)?;
    let started_at = Instant::now();
    session.on_connected(0);
    let mut client = Self {
      endpoints,
      session,
      transport,
      started_at,
      last_activity_ms: 0,
      awaiting_pong_since_ms: None,
    };
    client.flush_outbound()?;
    Ok(client)
  }

  /// Flushes all ready outbound actions from [`WsPriceSession`] through the backing transport.
  ///
  /// Returns [`WsClientError::HeartbeatTimeout`] if the session emitted [`WsOutbound::Reconnect`]
  /// after a pong timeout.
  pub fn flush_outbound(&mut self) -> Result<usize, WsClientError<T::Error>> {
    let mut sent = 0;
    while let Some(action) = self.session.poll_outbound() {
      match action {
        WsOutbound::SendText(text) => {
          self
            .transport
            .send_frame(WsFrame::Text(text.as_str().to_owned()))
            .map_err(WsClientError::Transport)?;
          sent += 1;
        }
        WsOutbound::SendPing => {
          self.awaiting_pong_since_ms = Some(elapsed_ms(self.started_at));
          self
            .transport
            .send_frame(WsFrame::Ping(Vec::new()))
            .map_err(WsClientError::Transport)?;
          sent += 1;
        }
        WsOutbound::SendPong(payload) => {
          self
            .transport
            .send_frame(WsFrame::Pong(payload))
            .map_err(WsClientError::Transport)?;
          sent += 1;
        }
        WsOutbound::Reconnect => {
          self.awaiting_pong_since_ms = None;
          self.session.on_disconnected();
          return Err(WsClientError::HeartbeatTimeout);
        }
        _ => {}
      }
    }
    Ok(sent)
  }

  /// Adds `pairs` to a filtered session and flushes the `"subscribe"` control frame using
  /// [`DefaultJsonCodec`].
  pub fn subscribe(&mut self, pairs: &[PairSymbol]) -> Result<bool, WsClientError<T::Error>> {
    self.subscribe_with_codec(pairs, &DefaultJsonCodec::default())
  }

  /// Adds `pairs` to a filtered session and flushes the `"subscribe"` control frame using a custom
  /// [`JsonCodec`].
  pub fn subscribe_with_codec<C: JsonCodec>(
    &mut self,
    pairs: &[PairSymbol],
    codec: &C,
  ) -> Result<bool, WsClientError<T::Error>> {
    let queued = self.session.subscribe(pairs, codec)?;
    self.flush_outbound()?;
    Ok(queued)
  }

  /// Removes `pairs` from a filtered session and flushes the `"unsubscribe"` control frame using
  /// [`DefaultJsonCodec`].
  pub fn unsubscribe(&mut self, pairs: &[PairSymbol]) -> Result<bool, WsClientError<T::Error>> {
    self.unsubscribe_with_codec(pairs, &DefaultJsonCodec::default())
  }

  /// Removes `pairs` from a filtered session and flushes the `"unsubscribe"` control frame using a
  /// custom [`JsonCodec`].
  pub fn unsubscribe_with_codec<C: JsonCodec>(
    &mut self,
    pairs: &[PairSymbol],
    codec: &C,
  ) -> Result<bool, WsClientError<T::Error>> {
    let queued = self.session.unsubscribe(pairs, codec)?;
    self.flush_outbound()?;
    Ok(queued)
  }

  /// Advances heartbeat timers, flushes outbound actions, and waits up to `read_timeout` for the
  /// next [`WsPriceEvent`] using [`DefaultJsonCodec`].
  ///
  /// Returns `Ok(None)` when `read_timeout` (or a non-event heartbeat tick) elapses without an
  /// event ready. Automatically replies to RFC 6455 Ping frames.
  pub fn next_event(
    &mut self,
    read_timeout: Option<Duration>,
  ) -> Result<Option<WsPriceEvent>, WsClientError<T::Error>> {
    self.next_event_with_codec(read_timeout, &DefaultJsonCodec::default())
  }

  /// Advances heartbeat timers, flushes outbound actions, and waits up to `read_timeout` for the
  /// next [`WsPriceEvent`] using a custom [`JsonCodec`].
  ///
  /// Returns `Ok(None)` when `read_timeout` (or a non-event heartbeat tick) elapses without an
  /// event ready. Automatically replies to RFC 6455 Ping frames.
  pub fn next_event_with_codec<C: JsonCodec>(
    &mut self,
    read_timeout: Option<Duration>,
    codec: &C,
  ) -> Result<Option<WsPriceEvent>, WsClientError<T::Error>> {
    loop {
      if let Some(ev) = self.session.poll_event() {
        return Ok(Some(ev));
      }
      self.session.on_tick(elapsed_ms(self.started_at));
      self.flush_outbound()?;

      let session_timeout = self
        .next_timeout_delay()
        .map(|delay| delay.max(Duration::from_millis(1)));
      let effective_timeout = match (read_timeout, session_timeout) {
        (Some(user), Some(session)) => Some(user.min(session)),
        (Some(user), None) => Some(user),
        (None, Some(session)) => Some(session),
        (None, None) => None,
      };

      match self
        .transport
        .read_frame(effective_timeout)
        .map_err(WsClientError::Transport)?
      {
        Some(WsFrame::Text(text)) => {
          let now = elapsed_ms(self.started_at);
          self.record_activity(now);
          self.session.on_text_frame(now, &text, codec)?;
          self.flush_outbound()?;
        }
        Some(WsFrame::Binary(bytes)) => {
          let text = text_from_bytes(bytes)?;
          let now = elapsed_ms(self.started_at);
          self.record_activity(now);
          self.session.on_text_frame(now, &text, codec)?;
          self.flush_outbound()?;
        }
        Some(WsFrame::Ping(payload)) => {
          let now = elapsed_ms(self.started_at);
          self.record_activity(now);
          self.session.on_ping(now, &payload);
          self.flush_outbound()?;
        }
        Some(WsFrame::Pong(_)) => {
          let now = elapsed_ms(self.started_at);
          self.record_activity(now);
          self.session.on_pong(now);
        }
        Some(WsFrame::Close) => {
          self.awaiting_pong_since_ms = None;
          self.session.on_disconnected();
          return Err(WsClientError::Closed);
        }
        None => {
          self.session.on_tick(elapsed_ms(self.started_at));
          self.flush_outbound()?;
          return Ok(None);
        }
      }
    }
  }

  /// Marks the session disconnected and initiates a clean WebSocket close handshake.
  pub fn close(&mut self) -> Result<(), WsClientError<T::Error>> {
    self.awaiting_pong_since_ms = None;
    self.session.on_disconnected();
    self.transport.close().map_err(WsClientError::Transport)
  }
}

/// Asynchronous Ostium WebSocket price stream client driving [`WsPriceSession`] over any
/// [`AsyncWsTransport`].
#[derive(Debug)]
pub struct AsyncWsClient<T> {
  endpoints: Endpoints,
  session: WsPriceSession,
  transport: T,
  started_at: Instant,
  last_activity_ms: u64,
  awaiting_pong_since_ms: Option<u64>,
}

impl<T> AsyncWsClient<T> {
  /// Returns the resolved Ostium [`Endpoints`].
  #[inline]
  pub const fn endpoints(&self) -> &Endpoints {
    &self.endpoints
  }

  /// Returns a shared reference to the underlying Sans-I/O [`WsPriceSession`].
  #[inline]
  pub const fn session(&self) -> &WsPriceSession {
    &self.session
  }

  /// Returns a mutable reference to the underlying Sans-I/O [`WsPriceSession`].
  #[inline]
  pub const fn session_mut(&mut self) -> &mut WsPriceSession {
    &mut self.session
  }

  /// Returns a shared reference to the session's live [`PriceCache`].
  #[inline]
  pub const fn price_cache(&self) -> &PriceCache {
    self.session.price_cache()
  }

  /// Returns `true` if a server `gap` or sequence discontinuity flagged a needed `GET /v1/prices`
  /// recovery snapshot.
  #[inline]
  pub const fn resync_needed(&self) -> bool {
    self.session.resync_needed()
  }

  /// Feeds a `GET /v1/prices` recovery snapshot into the session's [`PriceCache`] and clears
  /// [`resync_needed`](Self::resync_needed).
  #[inline]
  pub fn apply_rest_snapshot(&mut self, response: &PricesResponse) {
    self.session.apply_rest_snapshot(response);
  }

  /// Returns a shared reference to the backing WebSocket transport.
  #[inline]
  pub const fn transport(&self) -> &T {
    &self.transport
  }

  /// Returns a mutable reference to the backing WebSocket transport.
  #[inline]
  pub const fn transport_mut(&mut self) -> &mut T {
    &mut self.transport
  }

  /// Consumes this client and returns the backing WebSocket transport.
  #[inline]
  pub fn into_transport(self) -> T {
    self.transport
  }

  /// Returns the duration until the next heartbeat ping or pong-timeout deadline, if any.
  #[inline]
  pub fn next_timeout_delay(&self) -> Option<Duration> {
    compute_timeout_delay(
      &self.session,
      self.started_at,
      self.last_activity_ms,
      self.awaiting_pong_since_ms,
    )
  }

  #[inline]
  fn record_activity(&mut self, now_ms: u64) {
    self.last_activity_ms = now_ms;
    self.awaiting_pong_since_ms = None;
  }
}

impl<T: AsyncWsTransport> AsyncWsClient<T> {
  /// Establishes an asynchronous Ostium `/v1/prices/stream` connection using `connector` and
  /// `options`.
  pub async fn connect<C>(
    connector: &C,
    options: &WsClientOptions,
  ) -> Result<Self, WsClientError<T::Error>>
  where
    C: AsyncWsConnector<Transport = T>,
  {
    let (endpoints, resolved, mut session) = resolve_connect_parts(options)?;
    let transport = connector
      .connect(&resolved)
      .await
      .map_err(WsClientError::Transport)?;
    let started_at = Instant::now();
    session.on_connected(0);
    let mut client = Self {
      endpoints,
      session,
      transport,
      started_at,
      last_activity_ms: 0,
      awaiting_pong_since_ms: None,
    };
    client.flush_outbound().await?;
    Ok(client)
  }

  /// Flushes all ready outbound actions from [`WsPriceSession`] through the backing transport
  /// asynchronously.
  ///
  /// Returns [`WsClientError::HeartbeatTimeout`] if the session emitted [`WsOutbound::Reconnect`]
  /// after a pong timeout.
  pub async fn flush_outbound(&mut self) -> Result<usize, WsClientError<T::Error>> {
    let mut sent = 0;
    while let Some(action) = self.session.poll_outbound() {
      match action {
        WsOutbound::SendText(text) => {
          self
            .transport
            .send_frame(WsFrame::Text(text.as_str().to_owned()))
            .await
            .map_err(WsClientError::Transport)?;
          sent += 1;
        }
        WsOutbound::SendPing => {
          self.awaiting_pong_since_ms = Some(elapsed_ms(self.started_at));
          self
            .transport
            .send_frame(WsFrame::Ping(Vec::new()))
            .await
            .map_err(WsClientError::Transport)?;
          sent += 1;
        }
        WsOutbound::SendPong(payload) => {
          self
            .transport
            .send_frame(WsFrame::Pong(payload))
            .await
            .map_err(WsClientError::Transport)?;
          sent += 1;
        }
        WsOutbound::Reconnect => {
          self.awaiting_pong_since_ms = None;
          self.session.on_disconnected();
          return Err(WsClientError::HeartbeatTimeout);
        }
        _ => {}
      }
    }
    Ok(sent)
  }

  /// Advances heartbeat timers to the current monotonic clock, flushing any scheduled Ping frame
  /// and returning [`WsClientError::HeartbeatTimeout`] if a pong timeout elapsed.
  pub async fn tick_timeout(&mut self) -> Result<usize, WsClientError<T::Error>> {
    self.session.on_tick(elapsed_ms(self.started_at));
    self.flush_outbound().await
  }

  /// Adds `pairs` to a filtered session and flushes the `"subscribe"` control frame asynchronously
  /// using [`DefaultJsonCodec`].
  pub async fn subscribe(&mut self, pairs: &[PairSymbol]) -> Result<bool, WsClientError<T::Error>> {
    self
      .subscribe_with_codec(pairs, &DefaultJsonCodec::default())
      .await
  }

  /// Adds `pairs` to a filtered session and flushes the `"subscribe"` control frame asynchronously
  /// using a custom [`JsonCodec`].
  pub async fn subscribe_with_codec<C: JsonCodec>(
    &mut self,
    pairs: &[PairSymbol],
    codec: &C,
  ) -> Result<bool, WsClientError<T::Error>> {
    let queued = self.session.subscribe(pairs, codec)?;
    self.flush_outbound().await?;
    Ok(queued)
  }

  /// Removes `pairs` from a filtered session and flushes the `"unsubscribe"` control frame
  /// asynchronously using [`DefaultJsonCodec`].
  pub async fn unsubscribe(
    &mut self,
    pairs: &[PairSymbol],
  ) -> Result<bool, WsClientError<T::Error>> {
    self
      .unsubscribe_with_codec(pairs, &DefaultJsonCodec::default())
      .await
  }

  /// Removes `pairs` from a filtered session and flushes the `"unsubscribe"` control frame
  /// asynchronously using a custom [`JsonCodec`].
  pub async fn unsubscribe_with_codec<C: JsonCodec>(
    &mut self,
    pairs: &[PairSymbol],
    codec: &C,
  ) -> Result<bool, WsClientError<T::Error>> {
    let queued = self.session.unsubscribe(pairs, codec)?;
    self.flush_outbound().await?;
    Ok(queued)
  }

  /// Awaits the next [`WsPriceEvent`] using [`DefaultJsonCodec`], automatically replying to
  /// RFC 6455 Ping frames.
  pub async fn next_event(&mut self) -> Result<WsPriceEvent, WsClientError<T::Error>> {
    self
      .next_event_with_codec(&DefaultJsonCodec::default())
      .await
  }

  /// Awaits the next [`WsPriceEvent`] using a custom [`JsonCodec`], automatically replying to
  /// RFC 6455 Ping frames.
  pub async fn next_event_with_codec<C: JsonCodec>(
    &mut self,
    codec: &C,
  ) -> Result<WsPriceEvent, WsClientError<T::Error>> {
    loop {
      if let Some(ev) = self.session.poll_event() {
        return Ok(ev);
      }
      self.tick_timeout().await?;
      match self
        .transport
        .read_frame()
        .await
        .map_err(WsClientError::Transport)?
      {
        Some(WsFrame::Text(text)) => {
          let now = elapsed_ms(self.started_at);
          self.record_activity(now);
          self.session.on_text_frame(now, &text, codec)?;
          self.flush_outbound().await?;
        }
        Some(WsFrame::Binary(bytes)) => {
          let text = text_from_bytes(bytes)?;
          let now = elapsed_ms(self.started_at);
          self.record_activity(now);
          self.session.on_text_frame(now, &text, codec)?;
          self.flush_outbound().await?;
        }
        Some(WsFrame::Ping(payload)) => {
          let now = elapsed_ms(self.started_at);
          self.record_activity(now);
          self.session.on_ping(now, &payload);
          self.flush_outbound().await?;
        }
        Some(WsFrame::Pong(_)) => {
          let now = elapsed_ms(self.started_at);
          self.record_activity(now);
          self.session.on_pong(now);
        }
        Some(WsFrame::Close) | None => {
          self.awaiting_pong_since_ms = None;
          self.session.on_disconnected();
          return Err(WsClientError::Closed);
        }
      }
    }
  }

  /// Marks the session disconnected and initiates a clean WebSocket close handshake asynchronously.
  pub async fn close(&mut self) -> Result<(), WsClientError<T::Error>> {
    self.awaiting_pong_since_ms = None;
    self.session.on_disconnected();
    self
      .transport
      .close()
      .await
      .map_err(WsClientError::Transport)
  }
}

/// Blocking Ostium WebSocket client backed by [`tidecurl_transport::TungsteniteTransport`].
#[cfg(feature = "tungstenite")]
#[cfg_attr(
  docsrs,
  doc(cfg(all(feature = "std", feature = "tungstenite", feature = "serde")))
)]
pub type TungsteniteWsClient = SyncWsClient<TungsteniteTransport>;

#[cfg(feature = "tungstenite")]
impl TungsteniteWsClient {
  /// Connects synchronously to Ostium `/v1/prices/stream` using `tungstenite` and the shared
  /// default `rustls` configuration.
  pub fn connect_default(
    options: &WsClientOptions,
  ) -> Result<Self, WsClientError<<TungsteniteTransport as SyncWsTransport>::Error>> {
    let connector = TungsteniteConnector::new();
    Self::connect(&connector, options)
  }
}

/// Asynchronous Ostium WebSocket client backed by
/// [`tidecurl_transport::TokioTungsteniteTransport`].
#[cfg(feature = "tokio-tungstenite")]
#[cfg_attr(
  docsrs,
  doc(cfg(all(feature = "std", feature = "tokio-tungstenite", feature = "serde")))
)]
pub type TokioTungsteniteWsClient = AsyncWsClient<TokioTungsteniteTransport>;

#[cfg(feature = "tokio-tungstenite")]
impl TokioTungsteniteWsClient {
  /// Connects asynchronously to Ostium `/v1/prices/stream` using `tokio-tungstenite` and the
  /// shared default `rustls` configuration.
  pub async fn connect_default(
    options: &WsClientOptions,
  ) -> Result<Self, WsClientError<<TokioTungsteniteTransport as AsyncWsTransport>::Error>> {
    let connector = TokioTungsteniteConnector::new();
    Self::connect(&connector, options).await
  }
}
