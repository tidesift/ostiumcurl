//! WebSocket price stream wire models (`WS /v1/prices/stream`).
//!
//! Covers client filter messages (`subscribe`, `unsubscribe`), server frames (`snapshot`, `tick`,
//! `gap`, `ack`, `error`), and query-string path formatting. Server and client frame deserializers
//! support arbitrary JSON key ordering (including payload fields arriving before `"type"`) via
//! `no_std + alloc` value buffering without `serde(flatten)`.

// `packvec::Utf8Bytes` has immutable `Eq`/`Ord`/`Hash`; its internal `UnsafeCell` is layout-only.
#![allow(clippy::mutable_key_type)]

use std::{boxed::Box, collections::BTreeMap, string::String};

use vitrina::View;

use crate::{
  ThinVec, Utf8Bytes,
  enums::{WsAckFor, WsErrorCode},
  ids::PairSymbol,
  rest::prices::PriceTick,
};

/// Connection query selector for `WS /v1/prices/stream[?pairs=BTC-USD,EUR-USD]`.
///
/// An empty `pairs` list subscribes unfiltered to every scheduled asset on connect.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Default, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
pub struct WsPriceStreamQuery {
  /// Optional initial pair filter (`empty` connects unfiltered).
  #[view(get(const = false))]
  pairs: ThinVec<PairSymbol>,
}

impl WsPriceStreamQuery {
  /// Creates an unfiltered stream query subscribing to all scheduled pairs.
  #[inline]
  pub const fn all() -> Self {
    Self {
      pairs: ThinVec::empty(),
    }
  }

  /// Renders the canonical WebSocket path and query string (`/v1/prices/stream[?pairs=...]`).
  pub fn path_and_query(&self) -> String {
    let mut path = String::from("/v1/prices/stream");
    if !self.pairs.is_empty() {
      path.push_str("?pairs=");
      for (idx, pair) in self.pairs.iter().enumerate() {
        if idx > 0 {
          path.push(',');
        }
        path.push_str(pair.as_str());
      }
    }
    path
  }
}

/// Pair list carried by [`WsClientMessage::Subscribe`] and [`WsClientMessage::Unsubscribe`].
#[derive(Debug, Clone, PartialEq, Eq, Hash, Default, View)]
#[view(new(const, attrs(inline)), get(attrs(inline)))]
pub struct WsPairsPayload {
  /// Pair symbols to add to or remove from the active stream filter.
  pairs: ThinVec<PairSymbol>,
}

/// Client-to-server control frame sent over `WS /v1/prices/stream` (`"subscribe"` or
/// `"unsubscribe"`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(is(attrs(inline)), unwrap(attrs(inline)), try_unwrap(attrs(inline)))]
#[non_exhaustive]
pub enum WsClientMessage {
  /// Add `pairs` to the active connection filter (`{"type": "subscribe", "pairs": [...]}`).
  Subscribe(WsPairsPayload),
  /// Remove `pairs` from a filtered connection (`{"type": "unsubscribe", "pairs": [...]}`).
  Unsubscribe(WsPairsPayload),
}

impl WsClientMessage {
  /// Builds a `"subscribe"` control frame for `pairs`.
  #[inline]
  pub const fn subscribe(pairs: ThinVec<PairSymbol>) -> Self {
    Self::Subscribe(WsPairsPayload::new(pairs))
  }

  /// Builds an `"unsubscribe"` control frame for `pairs`.
  #[inline]
  pub const fn unsubscribe(pairs: ThinVec<PairSymbol>) -> Self {
    Self::Unsubscribe(WsPairsPayload::new(pairs))
  }

  /// Returns the wire `"type"` tag (`"subscribe"` or `"unsubscribe"`).
  #[inline]
  pub const fn wire_type(&self) -> &'static str {
    match self {
      Self::Subscribe(_) => "subscribe",
      Self::Unsubscribe(_) => "unsubscribe",
    }
  }

  /// Returns the pair slice carried by this control message.
  #[inline]
  pub fn pairs(&self) -> &[PairSymbol] {
    match self {
      Self::Subscribe(p) | Self::Unsubscribe(p) => p.pairs(),
    }
  }
}

/// Initial snapshot frame sent once on connect (`{"type": "snapshot", "seq": {...}, "data": [...]}`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
pub struct WsSnapshotFrame {
  /// Baseline connection-local sequence numbers keyed by [`PairSymbol`].
  seq: BTreeMap<PairSymbol, u64>,
  /// Initial [`PriceTick`] rows (omitting `schedule`).
  #[view(get(const = false))]
  data: ThinVec<PriceTick>,
}

/// Incremental single-pair price tick frame (`{"type": "tick", "seq": 42, "data": {...}}`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
pub struct WsTickFrame {
  /// Per-asset monotonic connection-local sequence number.
  seq: u64,
  /// Updated [`PriceTick`] (omitting `schedule`).
  data: PriceTick,
}

/// Slow-client backpressure gap notice (`{"type": "gap", "dropped": 17}`).
///
/// Signals that the server dropped ticks after exceeding its 1 MB per-client buffer; callers must
/// re-snapshot via `GET /v1/prices` because the stream performs no replay.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, View)]
#[view(view = copy, new(const, attrs(inline)), get(const, attrs(inline)))]
pub struct WsGapFrame {
  /// Number of ticks dropped for this connection.
  dropped: u64,
}

/// Acknowledgement for a client `subscribe` or `unsubscribe` control frame
/// (`{"type": "ack", "for": "subscribe", "pairCount": 2 | null | 0}`).
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, View)]
#[view(view = copy, new(const, attrs(inline)), get(const, attrs(inline)))]
pub struct WsAckFrame {
  /// Which client action was applied (wire key `"for"`).
  action: WsAckFor,
  /// Active filtered pair count: `None` (`null`) means unfiltered (all pairs), `Some(0)` means
  /// receiving nothing, and `Some(n)` means `n` subscribed pairs.
  pair_count: Option<u64>,
}

/// Rejection error frame returned for a client control frame
/// (`{"type": "error", "code": "no_filter", "message": "..."}`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(new(attrs(inline)), get(const, attrs(inline)))]
pub struct WsErrorFrame {
  /// Machine-readable rejection code (`malformed`, `unknown_type`, `invalid_pairs`, `no_filter`,
  /// `rate_limited`, or unrecognized future value).
  code: WsErrorCode,
  /// Human-readable error detail.
  #[view(new(into), get(const = false))]
  message: Utf8Bytes,
}

/// Server-to-client frame delivered over `WS /v1/prices/stream` (tagged on `"type"`).
///
/// Deserialization supports arbitrary JSON key ordering (including `"data"` or `"seq"` arriving
/// before `"type"`) via `no_std + alloc` value buffering while enforcing `strict-serde`
/// unknown-field rejection per variant.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(is(attrs(inline)), unwrap(attrs(inline)), try_unwrap(attrs(inline)))]
#[non_exhaustive]
pub enum WsServerMessage {
  /// Initial snapshot of all subscribed assets (`"snapshot"`).
  Snapshot(WsSnapshotFrame),
  /// Incremental per-asset price update (`"tick"`).
  Tick(Box<WsTickFrame>),
  /// Slow-client dropped-tick notice (`"gap"`).
  Gap(WsGapFrame),
  /// Acknowledgement for `subscribe` or `unsubscribe` (`"ack"`).
  Ack(WsAckFrame),
  /// Rejection error for a client control message (`"error"`).
  Error(WsErrorFrame),
}

impl WsServerMessage {
  /// Returns the wire `"type"` discriminator (`"snapshot"`, `"tick"`, `"gap"`, `"ack"`, or
  /// `"error"`).
  #[inline]
  pub const fn wire_type(&self) -> &'static str {
    match self {
      Self::Snapshot(_) => "snapshot",
      Self::Tick(_) => "tick",
      Self::Gap(_) => "gap",
      Self::Ack(_) => "ack",
      Self::Error(_) => "error",
    }
  }
}

#[cfg(feature = "serde")]
const _: () = {
  use core::fmt;
  #[cfg(not(feature = "strict-serde"))]
  use serde::de::IgnoredAny;
  use serde::{
    Deserialize, Deserializer, Serialize, Serializer,
    de::{Error as DeError, MapAccess, Visitor},
    ser::SerializeMap,
  };

  use crate::utils::serde::BufferedValue;

  const CLIENT_VARIANTS: &[&str] = &["subscribe", "unsubscribe"];
  const SERVER_VARIANTS: &[&str] = &["snapshot", "tick", "gap", "ack", "error"];
  #[cfg(feature = "strict-serde")]
  const SNAPSHOT_FIELDS: &[&str] = &["type", "seq", "data"];
  #[cfg(feature = "strict-serde")]
  const TICK_FIELDS: &[&str] = &["type", "seq", "data"];
  #[cfg(feature = "strict-serde")]
  const GAP_FIELDS: &[&str] = &["type", "dropped"];
  #[cfg(feature = "strict-serde")]
  const ACK_FIELDS: &[&str] = &["type", "for", "pairCount"];
  #[cfg(feature = "strict-serde")]
  const ERROR_FIELDS: &[&str] = &["type", "code", "message"];

  impl Serialize for WsClientMessage {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
      let mut map = serializer.serialize_map(Some(2))?;
      map.serialize_entry("type", self.wire_type())?;
      map.serialize_entry("pairs", self.pairs())?;
      map.end()
    }
  }

  impl<'de> Deserialize<'de> for WsClientMessage {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
      struct ClientMsgVisitor;

      impl<'de> Visitor<'de> for ClientMsgVisitor {
        type Value = WsClientMessage;

        fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
          formatter.write_str("a WebSocket price stream client message object")
        }

        fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Self::Value, A::Error> {
          let mut kind: Option<Utf8Bytes> = None;
          let mut pairs: Option<ThinVec<PairSymbol>> = None;

          while let Some(key) = map.next_key::<Utf8Bytes>()? {
            match key.as_str() {
              "type" => {
                if kind.is_some() {
                  return Err(A::Error::duplicate_field("type"));
                }
                kind = Some(map.next_value()?);
              }
              "pairs" => {
                if pairs.is_some() {
                  return Err(A::Error::duplicate_field("pairs"));
                }
                pairs = Some(map.next_value()?);
              }
              unknown => {
                #[cfg(feature = "strict-serde")]
                return Err(A::Error::unknown_field(unknown, &["type", "pairs"]));
                #[cfg(not(feature = "strict-serde"))]
                {
                  let _ = unknown;
                  let _: IgnoredAny = map.next_value()?;
                }
              }
            }
          }

          let kind = kind.ok_or_else(|| A::Error::missing_field("type"))?;
          let pairs = pairs.ok_or_else(|| A::Error::missing_field("pairs"))?;
          match kind.as_str() {
            "subscribe" => Ok(WsClientMessage::subscribe(pairs)),
            "unsubscribe" => Ok(WsClientMessage::unsubscribe(pairs)),
            other => Err(A::Error::unknown_variant(other, CLIENT_VARIANTS)),
          }
        }
      }

      deserializer.deserialize_map(ClientMsgVisitor)
    }
  }

  impl Serialize for WsServerMessage {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
      match self {
        Self::Snapshot(frame) => {
          let mut map = serializer.serialize_map(Some(3))?;
          map.serialize_entry("type", "snapshot")?;
          map.serialize_entry("seq", &frame.seq)?;
          map.serialize_entry("data", &frame.data)?;
          map.end()
        }
        Self::Tick(frame) => {
          let mut map = serializer.serialize_map(Some(3))?;
          map.serialize_entry("type", "tick")?;
          map.serialize_entry("seq", &frame.seq)?;
          map.serialize_entry("data", &frame.data)?;
          map.end()
        }
        Self::Gap(frame) => {
          let mut map = serializer.serialize_map(Some(2))?;
          map.serialize_entry("type", "gap")?;
          map.serialize_entry("dropped", &frame.dropped)?;
          map.end()
        }
        Self::Ack(frame) => {
          let mut map = serializer.serialize_map(Some(3))?;
          map.serialize_entry("type", "ack")?;
          map.serialize_entry("for", &frame.action)?;
          map.serialize_entry("pairCount", &frame.pair_count)?;
          map.end()
        }
        Self::Error(frame) => {
          let mut map = serializer.serialize_map(Some(3))?;
          map.serialize_entry("type", "error")?;
          map.serialize_entry("code", &frame.code)?;
          map.serialize_entry("message", frame.message.as_str())?;
          map.end()
        }
      }
    }
  }

  #[cfg(feature = "strict-serde")]
  fn reject_present<E: DeError>(
    present: bool,
    field: &'static str,
    expected: &'static [&'static str],
  ) -> Result<(), E> {
    if present {
      Err(E::unknown_field(field, expected))
    } else {
      Ok(())
    }
  }

  #[cfg(feature = "strict-serde")]
  fn expected_fields_for(tag: &str) -> &'static [&'static str] {
    match tag {
      "snapshot" => SNAPSHOT_FIELDS,
      "tick" => TICK_FIELDS,
      "gap" => GAP_FIELDS,
      "ack" => ACK_FIELDS,
      "error" => ERROR_FIELDS,
      _ => &["type"],
    }
  }

  impl<'de> Deserialize<'de> for WsServerMessage {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
      struct ServerMsgVisitor;

      impl<'de> Visitor<'de> for ServerMsgVisitor {
        type Value = WsServerMessage;

        fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
          formatter.write_str("a WebSocket price stream server frame object")
        }

        fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Self::Value, A::Error> {
          let mut kind: Option<Utf8Bytes> = None;

          let mut snapshot_seq: Option<BTreeMap<PairSymbol, u64>> = None;
          let mut tick_seq: Option<u64> = None;
          let mut raw_seq: Option<BufferedValue> = None;

          let mut snapshot_data: Option<ThinVec<PriceTick>> = None;
          let mut tick_data: Option<PriceTick> = None;
          let mut raw_data: Option<BufferedValue> = None;

          let mut dropped: Option<u64> = None;
          let mut ack_for: Option<WsAckFor> = None;
          let mut pair_count: Option<Option<u64>> = None;
          let mut code: Option<WsErrorCode> = None;
          let mut message: Option<Utf8Bytes> = None;

          while let Some(key) = map.next_key::<Utf8Bytes>()? {
            match key.as_str() {
              "type" => {
                if kind.is_some() {
                  return Err(A::Error::duplicate_field("type"));
                }
                kind = Some(map.next_value()?);
              }
              "seq" => {
                if snapshot_seq.is_some() || tick_seq.is_some() || raw_seq.is_some() {
                  return Err(A::Error::duplicate_field("seq"));
                }
                match kind.as_deref() {
                  Some("snapshot") => snapshot_seq = Some(map.next_value()?),
                  Some("tick") => tick_seq = Some(map.next_value()?),
                  Some(other) => {
                    #[cfg(feature = "strict-serde")]
                    return Err(A::Error::unknown_field("seq", expected_fields_for(other)));
                    #[cfg(not(feature = "strict-serde"))]
                    {
                      let _ = other;
                      let _: IgnoredAny = map.next_value()?;
                    }
                  }
                  None => raw_seq = Some(map.next_value()?),
                }
              }
              "data" => {
                if snapshot_data.is_some() || tick_data.is_some() || raw_data.is_some() {
                  return Err(A::Error::duplicate_field("data"));
                }
                match kind.as_deref() {
                  Some("snapshot") => snapshot_data = Some(map.next_value()?),
                  Some("tick") => tick_data = Some(map.next_value()?),
                  Some(other) => {
                    #[cfg(feature = "strict-serde")]
                    return Err(A::Error::unknown_field("data", expected_fields_for(other)));
                    #[cfg(not(feature = "strict-serde"))]
                    {
                      let _ = other;
                      let _: IgnoredAny = map.next_value()?;
                    }
                  }
                  None => raw_data = Some(map.next_value()?),
                }
              }
              "dropped" => {
                if dropped.is_some() {
                  return Err(A::Error::duplicate_field("dropped"));
                }
                if let Some(tag) = kind.as_deref()
                  && tag != "gap"
                {
                  #[cfg(feature = "strict-serde")]
                  return Err(A::Error::unknown_field("dropped", expected_fields_for(tag)));
                  #[cfg(not(feature = "strict-serde"))]
                  {
                    let _: IgnoredAny = map.next_value()?;
                    continue;
                  }
                }
                dropped = Some(map.next_value()?);
              }
              "for" => {
                if ack_for.is_some() {
                  return Err(A::Error::duplicate_field("for"));
                }
                if let Some(tag) = kind.as_deref()
                  && tag != "ack"
                {
                  #[cfg(feature = "strict-serde")]
                  return Err(A::Error::unknown_field("for", expected_fields_for(tag)));
                  #[cfg(not(feature = "strict-serde"))]
                  {
                    let _: IgnoredAny = map.next_value()?;
                    continue;
                  }
                }
                ack_for = Some(map.next_value()?);
              }
              "pairCount" => {
                if pair_count.is_some() {
                  return Err(A::Error::duplicate_field("pairCount"));
                }
                if let Some(tag) = kind.as_deref()
                  && tag != "ack"
                {
                  #[cfg(feature = "strict-serde")]
                  return Err(A::Error::unknown_field(
                    "pairCount",
                    expected_fields_for(tag),
                  ));
                  #[cfg(not(feature = "strict-serde"))]
                  {
                    let _: IgnoredAny = map.next_value()?;
                    continue;
                  }
                }
                pair_count = Some(map.next_value()?);
              }
              "code" => {
                if code.is_some() {
                  return Err(A::Error::duplicate_field("code"));
                }
                if let Some(tag) = kind.as_deref()
                  && tag != "error"
                {
                  #[cfg(feature = "strict-serde")]
                  return Err(A::Error::unknown_field("code", expected_fields_for(tag)));
                  #[cfg(not(feature = "strict-serde"))]
                  {
                    let _: IgnoredAny = map.next_value()?;
                    continue;
                  }
                }
                code = Some(map.next_value()?);
              }
              "message" => {
                if message.is_some() {
                  return Err(A::Error::duplicate_field("message"));
                }
                if let Some(tag) = kind.as_deref()
                  && tag != "error"
                {
                  #[cfg(feature = "strict-serde")]
                  return Err(A::Error::unknown_field("message", expected_fields_for(tag)));
                  #[cfg(not(feature = "strict-serde"))]
                  {
                    let _: IgnoredAny = map.next_value()?;
                    continue;
                  }
                }
                message = Some(map.next_value()?);
              }
              unknown => {
                #[cfg(feature = "strict-serde")]
                {
                  let expected = match kind.as_deref() {
                    Some(tag) => expected_fields_for(tag),
                    None => &[
                      "type",
                      "seq",
                      "data",
                      "dropped",
                      "for",
                      "pairCount",
                      "code",
                      "message",
                    ],
                  };
                  return Err(A::Error::unknown_field(unknown, expected));
                }
                #[cfg(not(feature = "strict-serde"))]
                {
                  let _ = unknown;
                  let _: IgnoredAny = map.next_value()?;
                }
              }
            }
          }

          let kind = kind.ok_or_else(|| A::Error::missing_field("type"))?;
          match kind.as_str() {
            "snapshot" => {
              #[cfg(feature = "strict-serde")]
              {
                reject_present::<A::Error>(dropped.is_some(), "dropped", SNAPSHOT_FIELDS)?;
                reject_present::<A::Error>(ack_for.is_some(), "for", SNAPSHOT_FIELDS)?;
                reject_present::<A::Error>(pair_count.is_some(), "pairCount", SNAPSHOT_FIELDS)?;
                reject_present::<A::Error>(code.is_some(), "code", SNAPSHOT_FIELDS)?;
                reject_present::<A::Error>(message.is_some(), "message", SNAPSHOT_FIELDS)?;
              }
              let seq = match (snapshot_seq, raw_seq) {
                (Some(s), None) => s,
                (None, Some(raw)) => raw.deserialize_into()?,
                (None, None) => return Err(A::Error::missing_field("seq")),
                (Some(_), Some(_)) => unreachable!(),
              };
              let data = match (snapshot_data, raw_data) {
                (Some(d), None) => d,
                (None, Some(raw)) => raw.deserialize_into()?,
                (None, None) => return Err(A::Error::missing_field("data")),
                (Some(_), Some(_)) => unreachable!(),
              };
              Ok(WsServerMessage::Snapshot(WsSnapshotFrame { seq, data }))
            }
            "tick" => {
              #[cfg(feature = "strict-serde")]
              {
                reject_present::<A::Error>(dropped.is_some(), "dropped", TICK_FIELDS)?;
                reject_present::<A::Error>(ack_for.is_some(), "for", TICK_FIELDS)?;
                reject_present::<A::Error>(pair_count.is_some(), "pairCount", TICK_FIELDS)?;
                reject_present::<A::Error>(code.is_some(), "code", TICK_FIELDS)?;
                reject_present::<A::Error>(message.is_some(), "message", TICK_FIELDS)?;
              }
              let seq = match (tick_seq, raw_seq) {
                (Some(s), None) => s,
                (None, Some(raw)) => raw.deserialize_into()?,
                (None, None) => return Err(A::Error::missing_field("seq")),
                (Some(_), Some(_)) => unreachable!(),
              };
              let data = match (tick_data, raw_data) {
                (Some(d), None) => d,
                (None, Some(raw)) => raw.deserialize_into()?,
                (None, None) => return Err(A::Error::missing_field("data")),
                (Some(_), Some(_)) => unreachable!(),
              };
              Ok(WsServerMessage::Tick(Box::new(WsTickFrame { seq, data })))
            }
            "gap" => {
              #[cfg(feature = "strict-serde")]
              {
                reject_present::<A::Error>(
                  snapshot_seq.is_some() || tick_seq.is_some() || raw_seq.is_some(),
                  "seq",
                  GAP_FIELDS,
                )?;
                reject_present::<A::Error>(
                  snapshot_data.is_some() || tick_data.is_some() || raw_data.is_some(),
                  "data",
                  GAP_FIELDS,
                )?;
                reject_present::<A::Error>(ack_for.is_some(), "for", GAP_FIELDS)?;
                reject_present::<A::Error>(pair_count.is_some(), "pairCount", GAP_FIELDS)?;
                reject_present::<A::Error>(code.is_some(), "code", GAP_FIELDS)?;
                reject_present::<A::Error>(message.is_some(), "message", GAP_FIELDS)?;
              }
              let dropped = dropped.ok_or_else(|| A::Error::missing_field("dropped"))?;
              Ok(WsServerMessage::Gap(WsGapFrame { dropped }))
            }
            "ack" => {
              #[cfg(feature = "strict-serde")]
              {
                reject_present::<A::Error>(
                  snapshot_seq.is_some() || tick_seq.is_some() || raw_seq.is_some(),
                  "seq",
                  ACK_FIELDS,
                )?;
                reject_present::<A::Error>(
                  snapshot_data.is_some() || tick_data.is_some() || raw_data.is_some(),
                  "data",
                  ACK_FIELDS,
                )?;
                reject_present::<A::Error>(dropped.is_some(), "dropped", ACK_FIELDS)?;
                reject_present::<A::Error>(code.is_some(), "code", ACK_FIELDS)?;
                reject_present::<A::Error>(message.is_some(), "message", ACK_FIELDS)?;
              }
              let action = ack_for.ok_or_else(|| A::Error::missing_field("for"))?;
              Ok(WsServerMessage::Ack(WsAckFrame {
                action,
                pair_count: pair_count.flatten(),
              }))
            }
            "error" => {
              #[cfg(feature = "strict-serde")]
              {
                reject_present::<A::Error>(
                  snapshot_seq.is_some() || tick_seq.is_some() || raw_seq.is_some(),
                  "seq",
                  ERROR_FIELDS,
                )?;
                reject_present::<A::Error>(
                  snapshot_data.is_some() || tick_data.is_some() || raw_data.is_some(),
                  "data",
                  ERROR_FIELDS,
                )?;
                reject_present::<A::Error>(dropped.is_some(), "dropped", ERROR_FIELDS)?;
                reject_present::<A::Error>(ack_for.is_some(), "for", ERROR_FIELDS)?;
                reject_present::<A::Error>(pair_count.is_some(), "pairCount", ERROR_FIELDS)?;
              }
              let code = code.ok_or_else(|| A::Error::missing_field("code"))?;
              let message = message.ok_or_else(|| A::Error::missing_field("message"))?;
              Ok(WsServerMessage::Error(WsErrorFrame { code, message }))
            }
            other => Err(A::Error::unknown_variant(other, SERVER_VARIANTS)),
          }
        }
      }

      deserializer.deserialize_map(ServerMsgVisitor)
    }
  }
};
