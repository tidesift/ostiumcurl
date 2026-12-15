//! Parse, validation, and Builder REST API error models for Ostium.

// `packvec::Utf8Bytes` has immutable `Eq`/`Ord`/`Hash`; its internal `UnsafeCell` is layout-only.
#![allow(clippy::mutable_key_type)]

#[cfg(any(feature = "std", feature = "alloc"))]
use std::collections::BTreeMap;

use thiserror::Error;
use vitrina::View;

#[cfg(any(feature = "std", feature = "alloc"))]
use crate::{ThinVec, Utf8Bytes, decimal::Decimal};

/// Error returned when parsing a [`Decimal`](crate::Decimal) fails.
#[derive(Debug, Clone, PartialEq, Error)]
#[error("invalid decimal value: {0}")]
pub struct ParseDecimalError(rust_decimal::Error);

impl ParseDecimalError {
  #[inline]
  pub(crate) const fn new(inner: rust_decimal::Error) -> Self {
    Self(inner)
  }
}

/// Error returned when parsing a closed enumeration from a wire string or ABI discriminant fails.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, Error, View)]
#[error("invalid value for {expected}")]
#[view(view = copy, get(const, attrs(inline)))]
pub struct ParseEnumError {
  /// Name of the target enumeration type.
  expected: &'static str,
}

impl ParseEnumError {
  /// Creates a [`ParseEnumError`] naming the expected enum type.
  #[inline]
  pub const fn new(expected: &'static str) -> Self {
    Self { expected }
  }
}

/// Error returned when parsing a fixed-width unsigned decimal integer (`Uint256` or `Price18`).
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, Error, View)]
#[view(view = copy, is(attrs(inline)))]
#[non_exhaustive]
pub enum ParseUintError {
  /// Input string was empty.
  #[error("cannot parse unsigned integer from empty string")]
  Empty,
  /// Input string contained a non-ASCII-digit character.
  #[error("invalid decimal digit in unsigned integer")]
  InvalidDigit,
  /// Input decimal value exceeded the target bit width.
  #[error("unsigned integer overflows target width")]
  Overflow,
}

/// Length mismatch payload carried by [`InvalidHexError::InvalidLength`].
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, View)]
#[view(view = copy, new(const, attrs(inline)), get(const, attrs(inline)))]
pub struct InvalidHexLength {
  /// Expected number of hexadecimal characters (excluding the `0x` prefix).
  expected: usize,
  /// Observed number of hexadecimal characters (excluding the `0x` prefix).
  actual: usize,
}

impl core::fmt::Display for InvalidHexLength {
  fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
    write!(
      f,
      "expected {} hex digits, got {}",
      self.expected, self.actual
    )
  }
}

/// Error returned when parsing or validating a `0x`-prefixed hexadecimal primitive fails.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, Error, View)]
#[view(
  view = copy,
  is(attrs(inline)),
  unwrap(attrs(inline)),
  try_unwrap(attrs(inline))
)]
#[non_exhaustive]
pub enum InvalidHexError {
  /// Input did not begin with `0x` or `0X`.
  #[error("invalid hex string: missing 0x prefix")]
  MissingPrefix,
  /// Fixed-length hex string had the wrong number of hex characters.
  #[error("invalid hex length: {0}")]
  InvalidLength(InvalidHexLength),
  /// Variable-length hex byte string had an odd number of hex digits.
  #[error("invalid hex bytes: odd number of hex digits")]
  OddLength,
  /// Variable-length hex byte string had no digits after `0x`.
  #[error("invalid hex bytes: empty payload after 0x prefix")]
  Empty,
  /// Input contained a non-ASCII-hexadecimal byte.
  #[error("invalid hex string: contains non-hex character")]
  InvalidChar,
}

/// Error returned when an unsupported EVM chain ID is provided to [`ChainId`](crate::ChainId).
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, Error, View)]
#[error(
  "unsupported Ostium chainId {chain_id}: expected 42161 (Arbitrum One) or 421614 (Arbitrum Sepolia)"
)]
#[view(view = copy, get(const, attrs(inline)))]
pub struct InvalidChainIdError {
  /// Rejected numeric chain ID (`0` when string parsing failed).
  chain_id: u64,
}

impl InvalidChainIdError {
  /// Creates an [`InvalidChainIdError`] for `chain_id`.
  #[inline]
  pub const fn new(chain_id: u64) -> Self {
    Self { chain_id }
  }
}

/// Error returned when constructing a [`Bps4`](crate::decimal::Bps4) outside its valid bounds.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, Error, View)]
#[error("invalid basis-point value {value}: expected 0..=10000 (or 1..=10000 for non-zero)")]
#[view(view = copy, get(const, attrs(inline)))]
pub struct InvalidBpsError {
  /// Rejected raw `1e4`-scaled basis-point value.
  value: u16,
}

impl InvalidBpsError {
  /// Creates an [`InvalidBpsError`] for `value`.
  #[inline]
  pub const fn new(value: u16) -> Self {
    Self { value }
  }
}

/// Error returned when constructing a zero [`Leverage2`](crate::decimal::Leverage2).
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, Error, View)]
#[error("invalid leverage {value}: must be >= 1 (PRECISION_2)")]
#[view(view = copy, get(const, attrs(inline)))]
pub struct InvalidLeverageError {
  /// Rejected raw `PRECISION_2` leverage value.
  value: u32,
}

impl InvalidLeverageError {
  /// Creates an [`InvalidLeverageError`] for `value`.
  #[inline]
  pub const fn new(value: u32) -> Self {
    Self { value }
  }
}

/// Error returned when a gasless intent violates Builder API numeric parameter bounds.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, Error, View)]
#[view(view = copy, is(attrs(inline)))]
#[non_exhaustive]
pub enum InvalidIntentBoundsError {
  /// `slippageP` must satisfy `0 < slippageP <= 100` (1% max on Builder API).
  #[error("invalid slippageP: Builder API requires 0 < slippageP <= 100")]
  SlippageOutOfRange,
  /// `closePercentage` must satisfy `0 < closePercentage <= 10000`.
  #[error("invalid closePercentage: Builder API requires 0 < closePercentage <= 10000")]
  ClosePercentageOutOfRange,
  /// Collateral or withdrawal amount must be strictly positive.
  #[error("invalid amount: must be strictly greater than zero")]
  ZeroAmount,
  /// Leverage must be strictly positive.
  #[error("invalid leverage: must be strictly greater than zero")]
  ZeroLeverage,
}

/// Pure `no_std + alloc` JSON value used for unstructured Zod `issues`, thrower `details`, and
/// GraphQL variables/extensions without coupling `ostiumcurl-types` to `serde_json`.
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(is(attrs(inline)), unwrap(attrs(inline)), try_unwrap(attrs(inline)))]
#[non_exhaustive]
pub enum JsonValue {
  /// JSON `null`.
  Null,
  /// JSON boolean.
  Bool(bool),
  /// Signed 64-bit JSON integer.
  I64(i64),
  /// Unsigned 64-bit JSON integer.
  U64(u64),
  /// Base-10 decimal / floating JSON number.
  Decimal(Decimal),
  /// JSON string.
  Str(Utf8Bytes),
  /// JSON array.
  Array(ThinVec<Self>),
  /// JSON object with deterministically ordered keys.
  Object(BTreeMap<Utf8Bytes, Self>),
}

#[cfg(all(feature = "serde", any(feature = "std", feature = "alloc")))]
const _: () = {
  use core::fmt;

  use serde::{
    Deserialize, Deserializer, Serialize, Serializer,
    de::{Error as DeError, MapAccess, SeqAccess, Visitor, value::SeqAccessDeserializer},
    ser::{SerializeMap, SerializeSeq},
  };

  impl Serialize for JsonValue {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
      match self {
        Self::Null => serializer.serialize_unit(),
        Self::Bool(v) => serializer.serialize_bool(*v),
        Self::I64(v) => serializer.serialize_i64(*v),
        Self::U64(v) => serializer.serialize_u64(*v),
        Self::Decimal(v) => v.serialize(serializer),
        Self::Str(v) => serializer.serialize_str(v.as_str()),
        Self::Array(items) => {
          let mut seq = serializer.serialize_seq(Some(items.len()))?;
          for item in items.iter() {
            seq.serialize_element(item)?;
          }
          seq.end()
        }
        Self::Object(entries) => {
          let mut map = serializer.serialize_map(Some(entries.len()))?;
          for (k, v) in entries {
            map.serialize_entry(k.as_str(), v)?;
          }
          map.end()
        }
      }
    }
  }

  impl<'de> Deserialize<'de> for JsonValue {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
      struct JsonValueVisitor;

      impl<'de> Visitor<'de> for JsonValueVisitor {
        type Value = JsonValue;

        fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
          formatter.write_str("any valid JSON value")
        }

        fn visit_unit<E: DeError>(self) -> Result<Self::Value, E> {
          Ok(JsonValue::Null)
        }

        fn visit_none<E: DeError>(self) -> Result<Self::Value, E> {
          Ok(JsonValue::Null)
        }

        fn visit_some<D: Deserializer<'de>>(
          self,
          deserializer: D,
        ) -> Result<Self::Value, D::Error> {
          JsonValue::deserialize(deserializer)
        }

        fn visit_bool<E: DeError>(self, v: bool) -> Result<Self::Value, E> {
          Ok(JsonValue::Bool(v))
        }

        fn visit_i64<E: DeError>(self, v: i64) -> Result<Self::Value, E> {
          Ok(JsonValue::I64(v))
        }

        fn visit_u64<E: DeError>(self, v: u64) -> Result<Self::Value, E> {
          Ok(JsonValue::U64(v))
        }

        fn visit_f64<E: DeError>(self, v: f64) -> Result<Self::Value, E> {
          if !v.is_finite() {
            return Err(E::custom("non-finite float in JSON value"));
          }
          let s = std::format!("{v}");
          Decimal::from_str_exact(&s)
            .or_else(|_| Decimal::from_scientific(&s))
            .map(JsonValue::Decimal)
            .map_err(E::custom)
        }

        fn visit_str<E: DeError>(self, v: &str) -> Result<Self::Value, E> {
          Utf8Bytes::try_copy_from_str(v)
            .map(JsonValue::Str)
            .map_err(E::custom)
        }

        fn visit_string<E: DeError>(self, v: std::string::String) -> Result<Self::Value, E> {
          Ok(JsonValue::Str(crate::utf8_from_string(v)))
        }

        fn visit_seq<A: SeqAccess<'de>>(self, seq: A) -> Result<Self::Value, A::Error> {
          ThinVec::<JsonValue>::deserialize(SeqAccessDeserializer::new(seq)).map(JsonValue::Array)
        }

        fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Self::Value, A::Error> {
          let mut entries = BTreeMap::new();
          while let Some((k, v)) = map.next_entry::<Utf8Bytes, JsonValue>()? {
            entries.insert(k, v);
          }
          Ok(JsonValue::Object(entries))
        }
      }

      deserializer.deserialize_any(JsonValueVisitor)
    }
  }
};

/// Standard Ostium Builder API framework error envelope (`{"error", "message", "issues"?,
/// "details"?, "stale"?}`).
///
/// Returned by all non-proxy error responses (HTTP `400`, `401`, `403`, `404`, `413`, `429`,
/// `500`, `502`, and `503` — where `503 GET /v1/prices` additionally carries `"stale": true`).
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
#[derive(Debug, Clone, PartialEq, Eq, Hash, Error, View)]
#[error("Ostium Builder API error ({error}): {message}")]
#[view(new(attrs(inline)), with(attrs(inline)), get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct BuilderFrameworkError {
  /// HTTP status name (for example, `"Bad Request"` or `"Too Many Requests"`).
  #[view(new(into), get(const = false))]
  error: Utf8Bytes,
  /// Human-readable error detail.
  #[view(new(into), get(const = false))]
  message: Utf8Bytes,
  /// Optional Zod validation issue list (present on `400` validation failures).
  #[view(option, default(value = None), get(const = false))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  issues: Option<ThinVec<JsonValue>>,
  /// Optional structured detail emitted by the server.
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  details: Option<JsonValue>,
  /// Optional feed-staleness marker (`Some(true)` on `503 GET /v1/prices`).
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  stale: Option<bool>,
}

/// Upstream proxy error envelope (`{"error"}`, omitting `"message"`), returned on `502` failures
/// from `POST /v1/ohlc`.
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
#[derive(Debug, Clone, PartialEq, Eq, Hash, Error, View)]
#[error("Ostium upstream proxy error: {error}")]
#[view(new(attrs(inline)), get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct BuilderUpstreamError {
  /// Human-readable upstream failure message.
  #[view(new(into), get(const = false))]
  error: Utf8Bytes,
}

/// Discriminated error body returned by Ostium Builder REST endpoints.
///
/// OpenAPI defines two incompatible error JSON shapes: standard framework errors
/// (`{"error", "message", ...}`) and OHLC upstream proxy errors (`{"error"}` without `"message"`).
/// This enum decodes both cleanly without `serde(untagged)` while enforcing `strict-serde`
/// unknown-field rejection.
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
#[derive(Debug, Clone, PartialEq, Eq, Hash, Error, View)]
#[view(is(attrs(inline)), unwrap(attrs(inline)), try_unwrap(attrs(inline)))]
#[non_exhaustive]
pub enum BuilderApiErrorBody {
  /// Standard framework error response carrying `"error"` and `"message"`.
  #[error("{0}")]
  Framework(BuilderFrameworkError),
  /// Upstream proxy error response carrying only `"error"` (for example, `502 POST /v1/ohlc`).
  #[error("{0}")]
  UpstreamProxy(BuilderUpstreamError),
}

#[cfg(any(feature = "std", feature = "alloc"))]
impl BuilderApiErrorBody {
  /// Returns the primary `"error"` string from either error envelope shape.
  #[inline]
  pub fn error(&self) -> &str {
    match self {
      Self::Framework(e) => e.error(),
      Self::UpstreamProxy(e) => e.error(),
    }
  }

  /// Returns the `"message"` detail when present (`Framework`), or falls back to `"error"`
  /// (`UpstreamProxy`).
  #[inline]
  pub fn detail(&self) -> &str {
    match self {
      Self::Framework(e) => e.message(),
      Self::UpstreamProxy(e) => e.error(),
    }
  }
}

#[cfg(all(feature = "serde", any(feature = "std", feature = "alloc")))]
const _: () = {
  use core::fmt;
  #[cfg(not(feature = "strict-serde"))]
  use serde::de::IgnoredAny;
  use serde::{
    Deserialize, Deserializer, Serialize, Serializer,
    de::{Error as DeError, MapAccess, Visitor},
  };

  impl Serialize for BuilderApiErrorBody {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
      match self {
        Self::Framework(e) => e.serialize(serializer),
        Self::UpstreamProxy(e) => e.serialize(serializer),
      }
    }
  }

  impl<'de> Deserialize<'de> for BuilderApiErrorBody {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
      struct ErrorBodyVisitor;

      impl<'de> Visitor<'de> for ErrorBodyVisitor {
        type Value = BuilderApiErrorBody;

        fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
          formatter.write_str("an Ostium Builder API error object")
        }

        fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Self::Value, A::Error> {
          let mut error: Option<Utf8Bytes> = None;
          let mut message: Option<Utf8Bytes> = None;
          let mut issues: Option<Option<ThinVec<JsonValue>>> = None;
          let mut details: Option<Option<JsonValue>> = None;
          let mut stale: Option<Option<bool>> = None;

          while let Some(key) = map.next_key::<Utf8Bytes>()? {
            match key.as_str() {
              "error" => {
                if error.is_some() {
                  return Err(A::Error::duplicate_field("error"));
                }
                error = Some(map.next_value()?);
              }
              "message" => {
                if message.is_some() {
                  return Err(A::Error::duplicate_field("message"));
                }
                message = Some(map.next_value()?);
              }
              "issues" => {
                if issues.is_some() {
                  return Err(A::Error::duplicate_field("issues"));
                }
                issues = Some(map.next_value()?);
              }
              "details" => {
                if details.is_some() {
                  return Err(A::Error::duplicate_field("details"));
                }
                details = Some(map.next_value()?);
              }
              "stale" => {
                if stale.is_some() {
                  return Err(A::Error::duplicate_field("stale"));
                }
                stale = Some(map.next_value()?);
              }
              unknown => {
                #[cfg(feature = "strict-serde")]
                return Err(A::Error::unknown_field(
                  unknown,
                  &["error", "message", "issues", "details", "stale"],
                ));
                #[cfg(not(feature = "strict-serde"))]
                {
                  let _ = unknown;
                  let _: IgnoredAny = map.next_value()?;
                }
              }
            }
          }

          let error = error.ok_or_else(|| A::Error::missing_field("error"))?;
          match message {
            Some(message) => Ok(BuilderApiErrorBody::Framework(BuilderFrameworkError {
              error,
              message,
              issues: issues.flatten(),
              details: details.flatten(),
              stale: stale.flatten(),
            })),
            None => {
              if issues.is_some() || details.is_some() || stale.is_some() {
                return Err(A::Error::missing_field("message"));
              }
              Ok(BuilderApiErrorBody::UpstreamProxy(BuilderUpstreamError {
                error,
              }))
            }
          }
        }
      }

      deserializer.deserialize_map(ErrorBodyVisitor)
    }
  }
};
