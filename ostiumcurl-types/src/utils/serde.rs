use core::{fmt, marker::PhantomData};
use std::{collections::BTreeMap, string::String, vec::Vec};

use crate::{
  Utf8Bytes,
  decimal::StringU64,
  enums::CancelReason,
  ids::{EvmAddress, PairId, ScheduleId, TimestampSec, TradeSlotIndex, TxHash},
};
use serde::{
  Deserialize, Deserializer, Serialize, Serializer,
  de::{
    DeserializeOwned, Error, IntoDeserializer, MapAccess, SeqAccess, Visitor,
    value::{MapAccessDeserializer, MapDeserializer, SeqDeserializer, StringDeserializer},
  },
  ser::SerializeMap,
};

/// Serializes a [`PairId`] as a decimal string (`"0"`) and deserializes from string or integer.
pub(crate) mod pair_id_as_str {
  use super::*;

  #[inline]
  pub(crate) fn serialize<S: Serializer>(value: &PairId, serializer: S) -> Result<S::Ok, S::Error> {
    serializer.collect_str(&value.get())
  }

  #[inline]
  pub(crate) fn deserialize<'de, D: Deserializer<'de>>(
    deserializer: D,
  ) -> Result<PairId, D::Error> {
    PairId::deserialize(deserializer)
  }
}

/// Serializes a [`TradeSlotIndex`] as a decimal string (`"3"`) and deserializes from string or integer.
pub(crate) mod trade_slot_index_as_str {
  use super::*;

  #[inline]
  pub(crate) fn serialize<S: Serializer>(
    value: &TradeSlotIndex,
    serializer: S,
  ) -> Result<S::Ok, S::Error> {
    serializer.collect_str(&value.get())
  }

  #[inline]
  pub(crate) fn deserialize<'de, D: Deserializer<'de>>(
    deserializer: D,
  ) -> Result<TradeSlotIndex, D::Error> {
    TradeSlotIndex::deserialize(deserializer)
  }
}

struct TimestampSecStrOrIntVisitor;

impl Visitor<'_> for TimestampSecStrOrIntVisitor {
  type Value = TimestampSec;

  fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
    formatter.write_str("a Unix seconds timestamp as a decimal string or integer")
  }

  fn visit_i64<E: Error>(self, value: i64) -> Result<Self::Value, E> {
    Ok(TimestampSec::new(value))
  }

  fn visit_u64<E: Error>(self, value: u64) -> Result<Self::Value, E> {
    i64::try_from(value)
      .map(TimestampSec::new)
      .map_err(|_| E::custom(format_args!("timestamp seconds out of i64 range: {value}")))
  }

  fn visit_str<E: Error>(self, value: &str) -> Result<Self::Value, E> {
    value
      .parse::<i64>()
      .map(TimestampSec::new)
      .map_err(|_| E::custom(format_args!("invalid Unix seconds string `{value}`")))
  }
}

struct OptTimestampSecStrOrIntVisitor;

impl<'de> Visitor<'de> for OptTimestampSecStrOrIntVisitor {
  type Value = Option<TimestampSec>;

  fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
    formatter.write_str("an optional Unix seconds timestamp as a decimal string, integer, or null")
  }

  fn visit_none<E: Error>(self) -> Result<Self::Value, E> {
    Ok(None)
  }

  fn visit_unit<E: Error>(self) -> Result<Self::Value, E> {
    Ok(None)
  }

  fn visit_some<D: Deserializer<'de>>(self, deserializer: D) -> Result<Self::Value, D::Error> {
    deserializer.deserialize_any(OptTimestampSecStrOrIntVisitor)
  }

  fn visit_i64<E: Error>(self, value: i64) -> Result<Self::Value, E> {
    Ok(Some(TimestampSec::new(value)))
  }

  fn visit_u64<E: Error>(self, value: u64) -> Result<Self::Value, E> {
    TimestampSecStrOrIntVisitor.visit_u64(value).map(Some)
  }

  fn visit_str<E: Error>(self, value: &str) -> Result<Self::Value, E> {
    if value.is_empty() {
      Ok(None)
    } else {
      TimestampSecStrOrIntVisitor.visit_str(value).map(Some)
    }
  }
}

/// Serializes a [`TimestampSec`] as a decimal string (`"1797303815"`) and deserializes from string
/// or integer.
pub(crate) mod timestamp_sec_as_str {
  use super::*;

  #[inline]
  pub(crate) fn serialize<S: Serializer>(
    value: &TimestampSec,
    serializer: S,
  ) -> Result<S::Ok, S::Error> {
    serializer.collect_str(&value.as_secs())
  }

  #[inline]
  pub(crate) fn deserialize<'de, D: Deserializer<'de>>(
    deserializer: D,
  ) -> Result<TimestampSec, D::Error> {
    deserializer.deserialize_any(TimestampSecStrOrIntVisitor)
  }
}

/// Optional [`TimestampSec`] serialized as a decimal string; empty string or `null` maps to `None`.
pub(crate) mod opt_timestamp_sec_as_str {
  use super::*;

  #[inline]
  pub(crate) fn serialize<S: Serializer>(
    value: &Option<TimestampSec>,
    serializer: S,
  ) -> Result<S::Ok, S::Error> {
    match value {
      Some(ts) => serializer.collect_str(&ts.as_secs()),
      None => serializer.serialize_none(),
    }
  }

  #[inline]
  pub(crate) fn deserialize<'de, D: Deserializer<'de>>(
    deserializer: D,
  ) -> Result<Option<TimestampSec>, D::Error> {
    deserializer.deserialize_option(OptTimestampSecStrOrIntVisitor)
  }
}

/// Optional [`StringU64`] where an empty string `""` or `null` deserializes to `None`.
pub(crate) mod opt_string_u64_or_empty {
  use super::*;

  struct OptStringU64Visitor;

  impl<'de> Visitor<'de> for OptStringU64Visitor {
    type Value = Option<StringU64>;

    fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
      formatter.write_str("an optional u64 decimal string, empty string, integer, or null")
    }

    fn visit_none<E: Error>(self) -> Result<Self::Value, E> {
      Ok(None)
    }

    fn visit_unit<E: Error>(self) -> Result<Self::Value, E> {
      Ok(None)
    }

    fn visit_some<D: Deserializer<'de>>(self, deserializer: D) -> Result<Self::Value, D::Error> {
      deserializer.deserialize_any(OptStringU64Visitor)
    }

    fn visit_u64<E: Error>(self, value: u64) -> Result<Self::Value, E> {
      Ok(Some(StringU64::new(value)))
    }

    fn visit_i64<E: Error>(self, value: i64) -> Result<Self::Value, E> {
      u64::try_from(value)
        .map(|v| Some(StringU64::new(v)))
        .map_err(|_| E::custom(format_args!("StringU64 out of range: {value}")))
    }

    fn visit_str<E: Error>(self, value: &str) -> Result<Self::Value, E> {
      if value.is_empty() {
        Ok(None)
      } else {
        value
          .parse::<u64>()
          .map(|v| Some(StringU64::new(v)))
          .map_err(|_| E::custom(format_args!("invalid StringU64 string `{value}`")))
      }
    }
  }

  #[inline]
  pub(crate) fn serialize<S: Serializer>(
    value: &Option<StringU64>,
    serializer: S,
  ) -> Result<S::Ok, S::Error> {
    match value {
      Some(v) => v.serialize(serializer),
      None => serializer.serialize_none(),
    }
  }

  #[inline]
  pub(crate) fn deserialize<'de, D: Deserializer<'de>>(
    deserializer: D,
  ) -> Result<Option<StringU64>, D::Error> {
    deserializer.deserialize_option(OptStringU64Visitor)
  }
}

/// Optional [`EvmAddress`] where an empty string `""` or `null` deserializes to `None`.
pub(crate) mod opt_evm_address_or_empty {
  use super::*;

  #[inline]
  pub(crate) fn serialize<S: Serializer>(
    value: &Option<EvmAddress>,
    serializer: S,
  ) -> Result<S::Ok, S::Error> {
    match value {
      Some(addr) => addr.serialize(serializer),
      None => serializer.serialize_none(),
    }
  }

  pub(crate) fn deserialize<'de, D: Deserializer<'de>>(
    deserializer: D,
  ) -> Result<Option<EvmAddress>, D::Error> {
    let raw = Option::<Utf8Bytes>::deserialize(deserializer)?;
    match raw {
      None => Ok(None),
      Some(s) if s.is_empty() => Ok(None),
      Some(s) => EvmAddress::from_hex(s.as_str())
        .map(Some)
        .map_err(D::Error::custom),
    }
  }
}

/// Optional [`TxHash`] where an empty string `""` or `null` deserializes to `None`.
pub(crate) mod opt_tx_hash_or_empty {
  use super::*;

  #[inline]
  pub(crate) fn serialize<S: Serializer>(
    value: &Option<TxHash>,
    serializer: S,
  ) -> Result<S::Ok, S::Error> {
    match value {
      Some(hash) => hash.serialize(serializer),
      None => serializer.serialize_none(),
    }
  }

  pub(crate) fn deserialize<'de, D: Deserializer<'de>>(
    deserializer: D,
  ) -> Result<Option<TxHash>, D::Error> {
    let raw = Option::<Utf8Bytes>::deserialize(deserializer)?;
    match raw {
      None => Ok(None),
      Some(s) if s.is_empty() => Ok(None),
      Some(s) => TxHash::from_hex(s.as_str())
        .map(Some)
        .map_err(D::Error::custom),
    }
  }
}

/// Optional [`CancelReason`] where `""` or `null` deserializes to `None`, while named reasons
/// (including `"NONE"`) or integer codes deserialize to `Some(CancelReason)`.
pub(crate) mod opt_cancel_reason_or_empty {
  use super::*;

  struct OptCancelReasonVisitor;

  impl<'de> Visitor<'de> for OptCancelReasonVisitor {
    type Value = Option<CancelReason>;

    fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
      formatter.write_str("an optional CancelReason string, empty string, u8 code, or null")
    }

    fn visit_none<E: Error>(self) -> Result<Self::Value, E> {
      Ok(None)
    }

    fn visit_unit<E: Error>(self) -> Result<Self::Value, E> {
      Ok(None)
    }

    fn visit_some<D: Deserializer<'de>>(self, deserializer: D) -> Result<Self::Value, D::Error> {
      deserializer.deserialize_any(OptCancelReasonVisitor)
    }

    fn visit_str<E: Error>(self, value: &str) -> Result<Self::Value, E> {
      if value.is_empty() {
        Ok(None)
      } else {
        value
          .parse::<CancelReason>()
          .map(Some)
          .map_err(|_| E::custom(format_args!("unknown CancelReason `{value}`")))
      }
    }

    fn visit_i64<E: Error>(self, value: i64) -> Result<Self::Value, E> {
      let code = u8::try_from(value)
        .map_err(|_| E::custom(format_args!("CancelReason code out of u8 range: {value}")))?;
      let reason = CancelReason::from_u8(code);
      #[cfg(feature = "strict-serde")]
      if reason.is_other() {
        return Err(E::custom(format_args!(
          "unknown CancelReason discriminant `{code}`"
        )));
      }
      Ok(Some(reason))
    }

    fn visit_u64<E: Error>(self, value: u64) -> Result<Self::Value, E> {
      let code = u8::try_from(value)
        .map_err(|_| E::custom(format_args!("CancelReason code out of u8 range: {value}")))?;
      let reason = CancelReason::from_u8(code);
      #[cfg(feature = "strict-serde")]
      if reason.is_other() {
        return Err(E::custom(format_args!(
          "unknown CancelReason discriminant `{code}`"
        )));
      }
      Ok(Some(reason))
    }
  }

  #[inline]
  pub(crate) fn serialize<S: Serializer>(
    value: &Option<CancelReason>,
    serializer: S,
  ) -> Result<S::Ok, S::Error> {
    match value {
      Some(reason) => reason.serialize(serializer),
      None => serializer.serialize_none(),
    }
  }

  #[inline]
  pub(crate) fn deserialize<'de, D: Deserializer<'de>>(
    deserializer: D,
  ) -> Result<Option<CancelReason>, D::Error> {
    deserializer.deserialize_option(OptCancelReasonVisitor)
  }
}

/// Serializes `BTreeMap<ScheduleId, V>` with stringified decimal keys (`"1"`, `"10"`) so JSON
/// serializers accept the object map, and deserializes string keys back into [`ScheduleId`].
pub(crate) mod schedules_map {
  use super::*;

  pub(crate) fn serialize<V, S>(
    map: &BTreeMap<ScheduleId, V>,
    serializer: S,
  ) -> Result<S::Ok, S::Error>
  where
    V: Serialize,
    S: Serializer,
  {
    let mut ser_map = serializer.serialize_map(Some(map.len()))?;
    for (id, value) in map {
      ser_map.serialize_entry(&ScheduleKeyStr(*id), value)?;
    }
    ser_map.end()
  }

  struct ScheduleKeyStr(ScheduleId);

  impl Serialize for ScheduleKeyStr {
    #[inline]
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
      serializer.collect_str(&self.0.get())
    }
  }

  pub(crate) fn deserialize<'de, V, D>(deserializer: D) -> Result<BTreeMap<ScheduleId, V>, D::Error>
  where
    V: Deserialize<'de>,
    D: Deserializer<'de>,
  {
    struct SchedulesVisitor<V>(PhantomData<V>);

    impl<'de, V: Deserialize<'de>> Visitor<'de> for SchedulesVisitor<V> {
      type Value = BTreeMap<ScheduleId, V>;

      fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("a map of string schedule IDs to Schedule objects")
      }

      fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Self::Value, A::Error> {
        let mut out = BTreeMap::new();
        while let Some((raw_key, value)) = map.next_entry::<Utf8Bytes, V>()? {
          let id = raw_key
            .as_str()
            .parse::<ScheduleId>()
            .map_err(|_| A::Error::custom(format_args!("invalid ScheduleId key `{raw_key}`")))?;
          if out.insert(id, value).is_some() {
            return Err(A::Error::custom(format_args!(
              "duplicate ScheduleId key `{raw_key}`"
            )));
          }
        }
        Ok(out)
      }
    }

    deserializer.deserialize_map(SchedulesVisitor(PhantomData))
  }
}

/// Owned value buffer used only when a JSON object places a discriminator-dependent payload
/// (`data`, `seq`, `intent`) before its tag (`type`).
///
/// Preserves exact entry order and duplicate map keys via `Vec<(Self, Self)>` so inner
/// `Deserialize` implementations enforce `strict-serde` duplicate/unknown-field rules identically
/// to the zero-allocation streaming fast path.
pub(crate) enum BufferedValue {
  Null,
  Bool(bool),
  I64(i64),
  U64(u64),
  I128(i128),
  U128(u128),
  F64(f64),
  Char(char),
  Str(String),
  Bytes(Vec<u8>),
  Seq(Vec<Self>),
  Map(Vec<(Self, Self)>),
}

impl BufferedValue {
  #[inline]
  pub(crate) fn deserialize_into<T, E>(self) -> Result<T, E>
  where
    T: DeserializeOwned,
    E: Error,
  {
    T::deserialize(BufferedDeserializer::<E>::new(self))
  }
}

impl<'de> Deserialize<'de> for BufferedValue {
  fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
    struct BufferedValueVisitor;

    impl<'de> Visitor<'de> for BufferedValueVisitor {
      type Value = BufferedValue;

      fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("any valid value")
      }

      fn visit_bool<E: Error>(self, v: bool) -> Result<Self::Value, E> {
        Ok(BufferedValue::Bool(v))
      }

      fn visit_i64<E: Error>(self, v: i64) -> Result<Self::Value, E> {
        Ok(BufferedValue::I64(v))
      }

      fn visit_u64<E: Error>(self, v: u64) -> Result<Self::Value, E> {
        Ok(BufferedValue::U64(v))
      }

      fn visit_i128<E: Error>(self, v: i128) -> Result<Self::Value, E> {
        Ok(BufferedValue::I128(v))
      }

      fn visit_u128<E: Error>(self, v: u128) -> Result<Self::Value, E> {
        Ok(BufferedValue::U128(v))
      }

      fn visit_f64<E: Error>(self, v: f64) -> Result<Self::Value, E> {
        Ok(BufferedValue::F64(v))
      }

      fn visit_char<E: Error>(self, v: char) -> Result<Self::Value, E> {
        Ok(BufferedValue::Char(v))
      }

      fn visit_str<E: Error>(self, v: &str) -> Result<Self::Value, E> {
        Ok(BufferedValue::Str(String::from(v)))
      }

      fn visit_string<E: Error>(self, v: String) -> Result<Self::Value, E> {
        Ok(BufferedValue::Str(v))
      }

      fn visit_bytes<E: Error>(self, v: &[u8]) -> Result<Self::Value, E> {
        Ok(BufferedValue::Bytes(Vec::from(v)))
      }

      fn visit_byte_buf<E: Error>(self, v: Vec<u8>) -> Result<Self::Value, E> {
        Ok(BufferedValue::Bytes(v))
      }

      fn visit_none<E: Error>(self) -> Result<Self::Value, E> {
        Ok(BufferedValue::Null)
      }

      fn visit_some<D: Deserializer<'de>>(self, deserializer: D) -> Result<Self::Value, D::Error> {
        BufferedValue::deserialize(deserializer)
      }

      fn visit_unit<E: Error>(self) -> Result<Self::Value, E> {
        Ok(BufferedValue::Null)
      }

      fn visit_newtype_struct<D: Deserializer<'de>>(
        self,
        deserializer: D,
      ) -> Result<Self::Value, D::Error> {
        BufferedValue::deserialize(deserializer)
      }

      fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<Self::Value, A::Error> {
        let mut items = Vec::with_capacity(seq.size_hint().unwrap_or(0).min(1024));
        while let Some(elem) = seq.next_element()? {
          items.push(elem);
        }
        Ok(BufferedValue::Seq(items))
      }

      fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Self::Value, A::Error> {
        let mut entries = Vec::with_capacity(map.size_hint().unwrap_or(0).min(1024));
        while let Some(entry) = map.next_entry()? {
          entries.push(entry);
        }
        Ok(BufferedValue::Map(entries))
      }
    }

    deserializer.deserialize_any(BufferedValueVisitor)
  }
}

pub(crate) struct BufferedDeserializer<E> {
  value: BufferedValue,
  _error: PhantomData<fn() -> E>,
}

impl<E> BufferedDeserializer<E> {
  #[inline]
  fn new(value: BufferedValue) -> Self {
    Self {
      value,
      _error: PhantomData,
    }
  }
}

impl<E: Error> IntoDeserializer<'_, E> for BufferedValue {
  type Deserializer = BufferedDeserializer<E>;

  #[inline]
  fn into_deserializer(self) -> Self::Deserializer {
    BufferedDeserializer::new(self)
  }
}

impl<'de, E: Error> Deserializer<'de> for BufferedDeserializer<E> {
  type Error = E;

  fn deserialize_any<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Self::Error> {
    match self.value {
      BufferedValue::Null => visitor.visit_unit(),
      BufferedValue::Bool(v) => visitor.visit_bool(v),
      BufferedValue::I64(v) => visitor.visit_i64(v),
      BufferedValue::U64(v) => visitor.visit_u64(v),
      BufferedValue::I128(v) => visitor.visit_i128(v),
      BufferedValue::U128(v) => visitor.visit_u128(v),
      BufferedValue::F64(v) => visitor.visit_f64(v),
      BufferedValue::Char(v) => visitor.visit_char(v),
      BufferedValue::Str(v) => visitor.visit_string(v),
      BufferedValue::Bytes(v) => visitor.visit_byte_buf(v),
      BufferedValue::Seq(items) => visitor.visit_seq(SeqDeserializer::new(items.into_iter())),
      BufferedValue::Map(entries) => visitor.visit_map(MapDeserializer::new(entries.into_iter())),
    }
  }

  fn deserialize_option<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Self::Error> {
    match self.value {
      BufferedValue::Null => visitor.visit_none(),
      other => visitor.visit_some(Self::new(other)),
    }
  }

  fn deserialize_newtype_struct<V: Visitor<'de>>(
    self,
    _name: &'static str,
    visitor: V,
  ) -> Result<V::Value, Self::Error> {
    visitor.visit_newtype_struct(self)
  }

  fn deserialize_enum<V: Visitor<'de>>(
    self,
    _name: &'static str,
    _variants: &'static [&'static str],
    visitor: V,
  ) -> Result<V::Value, Self::Error> {
    match self.value {
      BufferedValue::Str(s) => visitor.visit_enum(StringDeserializer::new(s)),
      BufferedValue::Map(entries) => visitor.visit_enum(MapAccessDeserializer::new(
        MapDeserializer::new(entries.into_iter()),
      )),
      other => Self::new(other).deserialize_any(visitor),
    }
  }

  fn deserialize_ignored_any<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Self::Error> {
    drop(self.value);
    visitor.visit_unit()
  }

  serde::forward_to_deserialize_any! {
    bool i8 i16 i32 i64 i128 u8 u16 u32 u64 u128 f32 f64 char str string
    bytes byte_buf unit unit_struct seq tuple tuple_struct map struct identifier
  }
}
