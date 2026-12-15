//! Exact base-10 decimals, precision-scaled Solidity parameter types, and string-encoded integer
//! wire newtypes for Ostium.

use core::{
  fmt,
  ops::{Add, Neg, Sub},
  str::FromStr,
};

use vitrina::View;

use crate::{
  Utf8Bytes,
  error::{InvalidBpsError, InvalidLeverageError, ParseDecimalError, ParseUintError},
};

/// Exact base-10 decimal seam for Ostium REST and WebSocket wire values.
///
/// Ostium mixes JSON numbers (`/v1/prices`, `/v1/depth`, `/v1/ohlc`, `/v1/pairs`, portfolio
/// endpoints) and exact base-10 decimal strings (`POST /v1/orders` execution summaries). This
/// transparent wrapper hides the underlying backend so the crate can swap decimal engines without
/// changing the public API. On deserialization it accepts JSON numbers (including
/// `serde_json/arbitrary_precision` raw tokens when enabled downstream), integer tokens, and
/// decimal or scientific strings; on serialization it emits canonical lossless base-10 strings.
#[derive(Debug, Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Default, View)]
#[view(view = copy, skip)]
#[repr(transparent)]
pub struct Decimal(rust_decimal::Decimal);

impl Decimal {
  /// The additive identity (`0`).
  pub const ZERO: Self = Self(rust_decimal::Decimal::ZERO);

  /// The multiplicative identity (`1`).
  pub const ONE: Self = Self(rust_decimal::Decimal::ONE);

  /// The value `10`.
  pub const TEN: Self = Self(rust_decimal::Decimal::TEN);

  /// Constructs a `Decimal` from raw 96-bit mantissa parts, sign flag, and base-10 scale
  /// (`0..=28`).
  #[inline]
  pub const fn from_parts(lo: u32, mid: u32, hi: u32, negative: bool, scale: u32) -> Self {
    Self(rust_decimal::Decimal::from_parts(
      lo, mid, hi, negative, scale,
    ))
  }

  /// Parses an exact base-10 decimal string without silent precision rounding.
  #[inline]
  pub fn from_str_exact(s: &str) -> Result<Self, ParseDecimalError> {
    rust_decimal::Decimal::from_str_exact(s)
      .map(Self)
      .map_err(ParseDecimalError::new)
  }

  /// Parses a scientific-notation decimal string (for example, `"1.5e-6"`).
  #[inline]
  pub fn from_scientific(s: &str) -> Result<Self, ParseDecimalError> {
    rust_decimal::Decimal::from_scientific(s)
      .map(Self)
      .map_err(ParseDecimalError::new)
  }

  /// Constructs a `Decimal` from a scaled signed 64-bit integer (`unscaled * 10^-decimals`).
  ///
  /// Returns `None` if `decimals > 28` or the value overflows 96-bit decimal precision.
  #[inline]
  pub fn from_scaled_i64(unscaled: i64, decimals: u8) -> Option<Self> {
    rust_decimal::Decimal::try_from_i128_with_scale(i128::from(unscaled), u32::from(decimals))
      .ok()
      .map(Self)
  }

  /// Constructs a `Decimal` from a scaled unsigned 64-bit integer (`unscaled * 10^-decimals`).
  ///
  /// Returns `None` if `decimals > 28` or the value overflows 96-bit decimal precision.
  #[inline]
  pub fn from_scaled_u64(unscaled: u64, decimals: u8) -> Option<Self> {
    rust_decimal::Decimal::try_from_i128_with_scale(i128::from(unscaled), u32::from(decimals))
      .ok()
      .map(Self)
  }

  /// Constructs a `Decimal` from a scaled signed 128-bit integer (`unscaled * 10^-decimals`).
  ///
  /// Returns `None` if `decimals > 28` or the value overflows 96-bit decimal precision.
  #[inline]
  pub fn from_scaled_i128(unscaled: i128, decimals: u8) -> Option<Self> {
    rust_decimal::Decimal::try_from_i128_with_scale(unscaled, u32::from(decimals))
      .ok()
      .map(Self)
  }

  /// Constructs a `Decimal` from a scaled unsigned 128-bit integer (`unscaled * 10^-decimals`).
  ///
  /// Returns `None` if `decimals > 28` or the value overflows 96-bit decimal precision.
  #[inline]
  pub fn from_scaled_u128(unscaled: u128, decimals: u8) -> Option<Self> {
    let signed = i128::try_from(unscaled).ok()?;
    rust_decimal::Decimal::try_from_i128_with_scale(signed, u32::from(decimals))
      .ok()
      .map(Self)
  }

  /// Returns `true` if the value is zero.
  #[inline]
  pub const fn is_zero(&self) -> bool {
    self.0.is_zero()
  }

  /// Returns `true` if the value is strictly less than zero.
  #[inline]
  pub const fn is_negative(&self) -> bool {
    self.0.is_sign_negative() && !self.0.is_zero()
  }

  /// Returns `true` if the value is strictly greater than zero.
  #[inline]
  pub const fn is_positive(&self) -> bool {
    self.0.is_sign_positive() && !self.0.is_zero()
  }

  /// Returns the number of fractional digits preserved by this value.
  #[inline]
  pub const fn scale(&self) -> u32 {
    self.0.scale()
  }

  /// Returns the absolute value of `self`.
  #[inline]
  pub fn abs(self) -> Self {
    Self(self.0.abs())
  }

  /// Strips trailing fractional zeros (for example, `"100.00"` becomes `"100"`).
  #[inline]
  pub fn normalize(self) -> Self {
    Self(self.0.normalize())
  }

  /// Checked addition, returning `None` on overflow.
  #[inline]
  pub fn checked_add(self, rhs: Self) -> Option<Self> {
    self.0.checked_add(rhs.0).map(Self)
  }

  /// Checked subtraction, returning `None` on overflow.
  #[inline]
  pub fn checked_sub(self, rhs: Self) -> Option<Self> {
    self.0.checked_sub(rhs.0).map(Self)
  }

  /// Checked multiplication, returning `None` on overflow.
  #[inline]
  pub fn checked_mul(self, rhs: Self) -> Option<Self> {
    self.0.checked_mul(rhs.0).map(Self)
  }

  /// Checked division, returning `None` on division by zero or overflow.
  #[inline]
  pub fn checked_div(self, rhs: Self) -> Option<Self> {
    self.0.checked_div(rhs.0).map(Self)
  }
}

impl fmt::Display for Decimal {
  #[inline]
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    self.0.fmt(f)
  }
}

impl FromStr for Decimal {
  type Err = ParseDecimalError;

  #[inline]
  fn from_str(s: &str) -> Result<Self, ParseDecimalError> {
    Self::from_str_exact(s)
  }
}

impl TryFrom<&str> for Decimal {
  type Error = ParseDecimalError;

  #[inline]
  fn try_from(s: &str) -> Result<Self, ParseDecimalError> {
    Self::from_str_exact(s)
  }
}

impl TryFrom<Utf8Bytes> for Decimal {
  type Error = ParseDecimalError;

  #[inline]
  fn try_from(s: Utf8Bytes) -> Result<Self, ParseDecimalError> {
    Self::from_str_exact(s.as_str())
  }
}

#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
impl TryFrom<std::string::String> for Decimal {
  type Error = ParseDecimalError;

  #[inline]
  fn try_from(s: std::string::String) -> Result<Self, ParseDecimalError> {
    Self::from_str_exact(s.as_str())
  }
}

macro_rules! impl_from_int {
  ($($int:ty),* $(,)?) => {
    $(
      impl From<$int> for Decimal {
        #[inline]
        fn from(value: $int) -> Self {
          Self(rust_decimal::Decimal::from(value))
        }
      }
    )*
  };
}

impl_from_int!(u8, u16, u32, u64, i8, i16, i32, i64);

impl Neg for Decimal {
  type Output = Self;

  #[inline]
  fn neg(self) -> Self::Output {
    Self(-self.0)
  }
}

impl Add for Decimal {
  type Output = Self;

  #[inline]
  fn add(self, rhs: Self) -> Self::Output {
    Self(self.0 + rhs.0)
  }
}

impl Sub for Decimal {
  type Output = Self;

  #[inline]
  fn sub(self, rhs: Self) -> Self::Output {
    Self(self.0 - rhs.0)
  }
}

#[cfg(feature = "serde")]
const _: () = {
  use serde::{
    Deserialize, Deserializer, Serialize, Serializer,
    de::{Error as DeError, MapAccess, Unexpected, Visitor},
  };

  struct StackBuf<const N: usize> {
    buf: [u8; N],
    len: usize,
  }

  impl<const N: usize> StackBuf<N> {
    const fn new() -> Self {
      Self {
        buf: [0_u8; N],
        len: 0,
      }
    }

    fn as_str(&self) -> &str {
      match core::str::from_utf8(&self.buf[..self.len]) {
        Ok(s) => s,
        Err(_) => unreachable!(),
      }
    }
  }

  impl<const N: usize> fmt::Write for StackBuf<N> {
    fn write_str(&mut self, s: &str) -> fmt::Result {
      let bytes = s.as_bytes();
      if bytes.len() > N - self.len {
        return Err(fmt::Error);
      }
      self.buf[self.len..self.len + bytes.len()].copy_from_slice(bytes);
      self.len += bytes.len();
      Ok(())
    }
  }

  #[inline]
  fn parse_decimal_str(s: &str) -> Result<Decimal, ParseDecimalError> {
    Decimal::from_str_exact(s).or_else(|_| Decimal::from_scientific(s))
  }

  struct ArbitraryPrecisionKey;

  impl Visitor<'_> for ArbitraryPrecisionKey {
    type Value = ();

    fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
      formatter.write_str("a serde_json arbitrary-precision number key")
    }

    fn visit_str<E: DeError>(self, value: &str) -> Result<(), E> {
      if value == "$serde_json::private::Number" {
        Ok(())
      } else {
        Err(E::unknown_field(value, &["$serde_json::private::Number"]))
      }
    }
  }

  impl<'de> Deserialize<'de> for ArbitraryPrecisionKey {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
      deserializer
        .deserialize_str(ArbitraryPrecisionKey)
        .map(|()| ArbitraryPrecisionKey)
    }
  }

  struct RawDecimalStr(Decimal);

  struct RawDecimalStrVisitor;

  impl Visitor<'_> for RawDecimalStrVisitor {
    type Value = RawDecimalStr;

    fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
      formatter.write_str("a base-10 decimal string")
    }

    fn visit_str<E: DeError>(self, value: &str) -> Result<Self::Value, E> {
      parse_decimal_str(value)
        .map(RawDecimalStr)
        .map_err(|_| E::invalid_value(Unexpected::Str(value), &self))
    }
  }

  impl<'de> Deserialize<'de> for RawDecimalStr {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
      deserializer.deserialize_str(RawDecimalStrVisitor)
    }
  }

  impl Serialize for Decimal {
    #[inline]
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
      S: Serializer,
    {
      rust_decimal::serde::str::serialize(&self.0, serializer)
    }
  }

  impl<'de> Deserialize<'de> for Decimal {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
      D: Deserializer<'de>,
    {
      struct DecimalVisitor;

      impl<'de> Visitor<'de> for DecimalVisitor {
        type Value = Decimal;

        fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
          formatter.write_str("a base-10 decimal number or decimal string")
        }

        fn visit_i64<E: DeError>(self, value: i64) -> Result<Self::Value, E> {
          Ok(Decimal(rust_decimal::Decimal::from(value)))
        }

        fn visit_u64<E: DeError>(self, value: u64) -> Result<Self::Value, E> {
          Ok(Decimal(rust_decimal::Decimal::from(value)))
        }

        fn visit_i128<E: DeError>(self, value: i128) -> Result<Self::Value, E> {
          rust_decimal::Decimal::try_from_i128_with_scale(value, 0)
            .map(Decimal)
            .map_err(|_| E::custom(format_args!("decimal out of range: {value}")))
        }

        fn visit_u128<E: DeError>(self, value: u128) -> Result<Self::Value, E> {
          Decimal::from_scaled_u128(value, 0)
            .ok_or_else(|| E::custom(format_args!("decimal out of range: {value}")))
        }

        fn visit_f64<E: DeError>(self, value: f64) -> Result<Self::Value, E> {
          if !value.is_finite() {
            return Err(E::invalid_value(Unexpected::Float(value), &self));
          }
          if value == 0.0 {
            return Ok(Decimal::ZERO);
          }
          let mut buf = StackBuf::<64>::new();
          if fmt::write(&mut buf, format_args!("{value}")).is_ok() {
            return parse_decimal_str(buf.as_str())
              .map_err(|_| E::invalid_value(Unexpected::Float(value), &self));
          }
          let mut exp_buf = StackBuf::<64>::new();
          fmt::write(&mut exp_buf, format_args!("{value:e}"))
            .map_err(|_| E::invalid_value(Unexpected::Float(value), &self))?;
          parse_decimal_str(exp_buf.as_str())
            .map_err(|_| E::invalid_value(Unexpected::Float(value), &self))
        }

        fn visit_str<E: DeError>(self, value: &str) -> Result<Self::Value, E> {
          parse_decimal_str(value).map_err(|_| E::invalid_value(Unexpected::Str(value), &self))
        }

        fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Self::Value, A::Error> {
          if map.next_key::<ArbitraryPrecisionKey>()?.is_none() {
            return Err(A::Error::invalid_type(Unexpected::Map, &self));
          }
          let RawDecimalStr(value) = map.next_value::<RawDecimalStr>()?;
          if map.next_key::<ArbitraryPrecisionKey>()?.is_some() {
            return Err(A::Error::custom(
              "unexpected extra field in arbitrary-precision number",
            ));
          }
          Ok(value)
        }
      }

      deserializer.deserialize_any(DecimalVisitor)
    }
  }
};

const fn parse_be_uint<const N: usize>(s: &str) -> Result<[u8; N], ParseUintError> {
  let raw = s.as_bytes();
  if raw.is_empty() {
    return Err(ParseUintError::Empty);
  }
  let mut out = [0_u8; N];
  let mut idx = 0;
  while idx < raw.len() {
    let b = raw[idx];
    if !b.is_ascii_digit() {
      return Err(ParseUintError::InvalidDigit);
    }
    let mut carry = (b - b'0') as u16;
    let mut j = N;
    while j > 0 {
      j -= 1;
      let acc = (out[j] as u16) * 10 + carry;
      out[j] = (acc & 0xff) as u8;
      carry = acc >> 8;
    }
    if carry != 0 {
      return Err(ParseUintError::Overflow);
    }
    idx += 1;
  }
  Ok(out)
}

fn format_be_uint_buf<const N: usize, const BUF: usize>(bytes: &[u8; N]) -> ([u8; BUF], usize) {
  let mut work = *bytes;
  let mut digits = [0_u8; BUF];
  let mut pos = BUF;
  loop {
    let mut rem: u16 = 0;
    let mut non_zero = false;
    for byte in &mut work {
      let acc = (rem << 8) | u16::from(*byte);
      let q = (acc / 10) as u8;
      rem = acc % 10;
      *byte = q;
      if q != 0 {
        non_zero = true;
      }
    }
    pos -= 1;
    digits[pos] = b'0' + (rem as u8);
    if !non_zero {
      break;
    }
  }
  (digits, pos)
}

/// Big-endian unsigned 256-bit integer (`uint256`) for Solidity ABI fields, EIP-712 intent
/// nonces, `OpenIntent.slippageP`, and ERC-2612 USDC permit allowances (including `u256::MAX`).
///
/// Serializes as a canonical base-10 decimal JSON string and deserializes from a base-10 decimal
/// string or unsigned JSON integer without heap allocation.
#[derive(Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Default, View)]
#[view(view = copy, skip)]
#[repr(transparent)]
pub struct Uint256([u8; 32]);

impl Uint256 {
  /// The value `0`.
  pub const ZERO: Self = Self([0_u8; 32]);

  /// The value `1`.
  pub const ONE: Self = {
    let mut b = [0_u8; 32];
    b[31] = 1;
    Self(b)
  };

  /// The maximum `uint256` value (`2^256 - 1`), commonly signed for unlimited ERC-2612 permits.
  pub const MAX: Self = Self([0xff_u8; 32]);

  /// Creates a [`Uint256`] from 32 big-endian bytes.
  #[inline]
  pub const fn from_be_bytes(bytes: [u8; 32]) -> Self {
    Self(bytes)
  }

  /// Returns the 32 big-endian bytes of this value.
  #[inline]
  pub const fn to_be_bytes(self) -> [u8; 32] {
    self.0
  }

  /// Creates a [`Uint256`] from a `u64`.
  #[inline]
  pub const fn from_u64(value: u64) -> Self {
    Self::from_u128(value as u128)
  }

  /// Creates a [`Uint256`] from a `u128`.
  #[inline]
  pub const fn from_u128(value: u128) -> Self {
    let be = value.to_be_bytes();
    let mut out = [0_u8; 32];
    let mut i = 0;
    while i < 16 {
      out[16 + i] = be[i];
      i += 1;
    }
    Self(out)
  }

  /// Converts to `u128`, returning `None` if the value exceeds `u128::MAX`.
  #[inline]
  pub const fn try_to_u128(self) -> Option<u128> {
    let mut i = 0;
    while i < 16 {
      if self.0[i] != 0 {
        return None;
      }
      i += 1;
    }
    let mut lo = [0_u8; 16];
    let mut j = 0;
    while j < 16 {
      lo[j] = self.0[16 + j];
      j += 1;
    }
    Some(u128::from_be_bytes(lo))
  }

  /// Converts to `u64`, returning `None` if the value exceeds `u64::MAX`.
  #[inline]
  pub const fn try_to_u64(self) -> Option<u64> {
    match self.try_to_u128() {
      Some(v) if v <= u64::MAX as u128 => Some(v as u64),
      _ => None,
    }
  }

  /// Returns `true` if the value equals `0`.
  #[inline]
  pub const fn is_zero(self) -> bool {
    let mut i = 0;
    while i < 32 {
      if self.0[i] != 0 {
        return false;
      }
      i += 1;
    }
    true
  }

  /// Parses an unsigned base-10 decimal string into a [`Uint256`].
  #[inline]
  pub const fn from_dec_str(s: &str) -> Result<Self, ParseUintError> {
    match parse_be_uint::<32>(s) {
      Ok(bytes) => Ok(Self(bytes)),
      Err(err) => Err(err),
    }
  }
}

impl From<u64> for Uint256 {
  #[inline]
  fn from(value: u64) -> Self {
    Self::from_u64(value)
  }
}

impl From<u128> for Uint256 {
  #[inline]
  fn from(value: u128) -> Self {
    Self::from_u128(value)
  }
}

impl fmt::Display for Uint256 {
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    let (digits, start) = format_be_uint_buf::<32, 80>(&self.0);
    match core::str::from_utf8(&digits[start..]) {
      Ok(s) => f.write_str(s),
      Err(_) => unreachable!(),
    }
  }
}

impl fmt::Debug for Uint256 {
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    f.write_str("Uint256(")?;
    fmt::Display::fmt(self, f)?;
    f.write_str(")")
  }
}

impl FromStr for Uint256 {
  type Err = ParseUintError;

  #[inline]
  fn from_str(s: &str) -> Result<Self, ParseUintError> {
    Self::from_dec_str(s)
  }
}

#[cfg(feature = "serde")]
const _: () = {
  use serde::{
    Deserialize, Deserializer, Serialize, Serializer,
    de::{Error as DeError, Visitor},
  };

  impl Serialize for Uint256 {
    #[inline]
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
      let (digits, start) = format_be_uint_buf::<32, 80>(&self.0);
      match core::str::from_utf8(&digits[start..]) {
        Ok(s) => serializer.serialize_str(s),
        Err(_) => unreachable!(),
      }
    }
  }

  impl<'de> Deserialize<'de> for Uint256 {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
      struct Uint256Visitor;

      impl Visitor<'_> for Uint256Visitor {
        type Value = Uint256;

        fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
          formatter.write_str("a uint256 decimal string or unsigned integer")
        }

        fn visit_u64<E: DeError>(self, value: u64) -> Result<Self::Value, E> {
          Ok(Uint256::from_u64(value))
        }

        fn visit_u128<E: DeError>(self, value: u128) -> Result<Self::Value, E> {
          Ok(Uint256::from_u128(value))
        }

        fn visit_i64<E: DeError>(self, value: i64) -> Result<Self::Value, E> {
          u64::try_from(value)
            .map(Uint256::from_u64)
            .map_err(|_| E::custom(format_args!("negative uint256 value: {value}")))
        }

        fn visit_str<E: DeError>(self, value: &str) -> Result<Self::Value, E> {
          Uint256::from_dec_str(value).map_err(E::custom)
        }
      }

      deserializer.deserialize_any(Uint256Visitor)
    }
  }
};

/// Fixed-scale `PRECISION_18` Solidity `uint192` price (`raw = price * 10^18`).
///
/// Used across `IOstiumTradingStorage.Trade` (`openPrice`, `tp`, `sl`), `OpenLimitOrder`,
/// `PendingMarketOrderV2`, `OpenIntent`, and `CloseIntent`. Serializes as a canonical base-10
/// decimal JSON string (for example, `"79680280000000000000000"` for `79680.28`, `"0"` when unset).
#[derive(Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Default, View)]
#[view(view = copy, skip)]
#[repr(transparent)]
pub struct Price18([u8; 24]);

impl Price18 {
  /// Number of decimal places (`18`).
  pub const DECIMALS: u8 = 18;

  /// Sentinel zero price (`0`, indicating unset TP/SL).
  pub const ZERO: Self = Self([0_u8; 24]);

  /// Maximum `uint192` value (`2^192 - 1`).
  pub const MAX: Self = Self([0xff_u8; 24]);

  /// Creates a [`Price18`] from 24 big-endian bytes.
  #[inline]
  pub const fn from_be_bytes(bytes: [u8; 24]) -> Self {
    Self(bytes)
  }

  /// Returns the 24 big-endian bytes of this `uint192` price.
  #[inline]
  pub const fn to_be_bytes(self) -> [u8; 24] {
    self.0
  }

  /// Creates a [`Price18`] from a `u128` raw `1e18`-scaled integer.
  #[inline]
  pub const fn from_u128(value: u128) -> Self {
    let be = value.to_be_bytes();
    let mut out = [0_u8; 24];
    let mut i = 0;
    while i < 16 {
      out[8 + i] = be[i];
      i += 1;
    }
    Self(out)
  }

  /// Converts to `u128`, returning `None` if the value exceeds `u128::MAX`.
  #[inline]
  pub const fn try_to_u128(self) -> Option<u128> {
    let mut i = 0;
    while i < 8 {
      if self.0[i] != 0 {
        return None;
      }
      i += 1;
    }
    let mut lo = [0_u8; 16];
    let mut j = 0;
    while j < 16 {
      lo[j] = self.0[8 + j];
      j += 1;
    }
    Some(u128::from_be_bytes(lo))
  }

  /// Returns `true` if the scaled price equals `0`.
  #[inline]
  pub const fn is_zero(self) -> bool {
    let mut i = 0;
    while i < 24 {
      if self.0[i] != 0 {
        return false;
      }
      i += 1;
    }
    true
  }

  /// Converts this `1e18`-scaled price into a human-scale [`Decimal`], returning `None` if the
  /// raw integer exceeds 96-bit decimal precision.
  #[inline]
  pub fn to_decimal(self) -> Option<Decimal> {
    let raw = self.try_to_u128()?;
    Decimal::from_scaled_u128(raw, Self::DECIMALS)
  }

  /// Parses an unsigned base-10 decimal string into a [`Price18`].
  #[inline]
  pub const fn from_dec_str(s: &str) -> Result<Self, ParseUintError> {
    match parse_be_uint::<24>(s) {
      Ok(bytes) => Ok(Self(bytes)),
      Err(err) => Err(err),
    }
  }
}

impl From<u128> for Price18 {
  #[inline]
  fn from(value: u128) -> Self {
    Self::from_u128(value)
  }
}

impl fmt::Display for Price18 {
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    let (digits, start) = format_be_uint_buf::<24, 64>(&self.0);
    match core::str::from_utf8(&digits[start..]) {
      Ok(s) => f.write_str(s),
      Err(_) => unreachable!(),
    }
  }
}

impl fmt::Debug for Price18 {
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    f.write_str("Price18(")?;
    fmt::Display::fmt(self, f)?;
    f.write_str(")")
  }
}

impl FromStr for Price18 {
  type Err = ParseUintError;

  #[inline]
  fn from_str(s: &str) -> Result<Self, ParseUintError> {
    Self::from_dec_str(s)
  }
}

#[cfg(feature = "serde")]
const _: () = {
  use serde::{
    Deserialize, Deserializer, Serialize, Serializer,
    de::{Error as DeError, Visitor},
  };

  impl Serialize for Price18 {
    #[inline]
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
      let (digits, start) = format_be_uint_buf::<24, 64>(&self.0);
      match core::str::from_utf8(&digits[start..]) {
        Ok(s) => serializer.serialize_str(s),
        Err(_) => unreachable!(),
      }
    }
  }

  impl<'de> Deserialize<'de> for Price18 {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
      struct Price18Visitor;

      impl Visitor<'_> for Price18Visitor {
        type Value = Price18;

        fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
          formatter.write_str("a uint192 1e18-scaled price decimal string or unsigned integer")
        }

        fn visit_u64<E: DeError>(self, value: u64) -> Result<Self::Value, E> {
          Ok(Price18::from_u128(u128::from(value)))
        }

        fn visit_u128<E: DeError>(self, value: u128) -> Result<Self::Value, E> {
          Ok(Price18::from_u128(value))
        }

        fn visit_i64<E: DeError>(self, value: i64) -> Result<Self::Value, E> {
          u64::try_from(value)
            .map(|v| Price18::from_u128(u128::from(v)))
            .map_err(|_| E::custom(format_args!("negative Price18 value: {value}")))
        }

        fn visit_str<E: DeError>(self, value: &str) -> Result<Self::Value, E> {
          Price18::from_dec_str(value).map_err(E::custom)
        }
      }

      deserializer.deserialize_any(Price18Visitor)
    }
  }
};

/// Fixed-scale `PRECISION_6` USDC collateral / amount (`raw = usdc * 10^6`, e.g. `10_000_000` =
/// 10 USDC).
///
/// Serializes as a decimal JSON string matching `OpenIntent.collateral` and
/// `RemoveCollateralIntent.removeAmount`, and deserializes from either a decimal string or
/// unsigned integer.
#[derive(Debug, Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Default, View)]
#[view(view = copy, skip)]
#[repr(transparent)]
pub struct UsdcAmount6(u128);

impl UsdcAmount6 {
  /// Number of USDC decimal places (`6`).
  pub const DECIMALS: u8 = 6;

  /// Zero USDC (`0`).
  pub const ZERO: Self = Self(0);

  /// Creates a [`UsdcAmount6`] from raw `1e6`-scaled micro-USDC units.
  #[inline]
  pub const fn new(raw: u128) -> Self {
    Self(raw)
  }

  /// Returns the raw `1e6`-scaled micro-USDC integer.
  #[inline]
  pub const fn get(self) -> u128 {
    self.0
  }

  /// Returns `true` if the amount equals `0`.
  #[inline]
  pub const fn is_zero(self) -> bool {
    self.0 == 0
  }

  /// Widens this amount into a Solidity `uint256` ([`Uint256`]).
  #[inline]
  pub const fn to_u256(self) -> Uint256 {
    Uint256::from_u128(self.0)
  }

  /// Converts to a human-scale [`Decimal`], returning `None` if the raw integer overflows 96-bit
  /// decimal precision.
  #[inline]
  pub fn to_decimal(self) -> Option<Decimal> {
    Decimal::from_scaled_u128(self.0, Self::DECIMALS)
  }
}

impl From<u128> for UsdcAmount6 {
  #[inline]
  fn from(raw: u128) -> Self {
    Self(raw)
  }
}

impl From<UsdcAmount6> for u128 {
  #[inline]
  fn from(amount: UsdcAmount6) -> Self {
    amount.0
  }
}

impl fmt::Display for UsdcAmount6 {
  #[inline]
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    fmt::Display::fmt(&self.0, f)
  }
}

impl FromStr for UsdcAmount6 {
  type Err = core::num::ParseIntError;

  #[inline]
  fn from_str(s: &str) -> Result<Self, core::num::ParseIntError> {
    s.parse::<u128>().map(Self)
  }
}

#[cfg(feature = "serde")]
const _: () = {
  use serde::{
    Deserialize, Deserializer, Serialize, Serializer,
    de::{Error as DeError, Visitor},
  };

  impl Serialize for UsdcAmount6 {
    #[inline]
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
      serializer.collect_str(&self.0)
    }
  }

  impl<'de> Deserialize<'de> for UsdcAmount6 {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
      struct UsdcVisitor;

      impl Visitor<'_> for UsdcVisitor {
        type Value = UsdcAmount6;

        fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
          formatter.write_str("a 1e6-scaled USDC decimal string or unsigned integer")
        }

        fn visit_u64<E: DeError>(self, value: u64) -> Result<Self::Value, E> {
          Ok(UsdcAmount6(u128::from(value)))
        }

        fn visit_u128<E: DeError>(self, value: u128) -> Result<Self::Value, E> {
          Ok(UsdcAmount6(value))
        }

        fn visit_i64<E: DeError>(self, value: i64) -> Result<Self::Value, E> {
          u128::try_from(value)
            .map(UsdcAmount6)
            .map_err(|_| E::custom(format_args!("negative UsdcAmount6 value: {value}")))
        }

        fn visit_str<E: DeError>(self, value: &str) -> Result<Self::Value, E> {
          value
            .parse::<u128>()
            .map(UsdcAmount6)
            .map_err(|_| E::custom(format_args!("invalid UsdcAmount6 string `{value}`")))
        }
      }

      deserializer.deserialize_any(UsdcVisitor)
    }
  }
};

/// Fixed-scale `PRECISION_2` Solidity `uint32` leverage (`1000` = `10.00x`).
///
/// Serializes as a JSON integer matching `OpenIntent.leverage` and deserializes from either a
/// JSON integer or decimal string.
#[derive(Debug, Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Default, View)]
#[view(view = copy, skip)]
#[repr(transparent)]
pub struct Leverage2(u32);

impl Leverage2 {
  /// Number of decimal places (`2`; `100` = `1x`).
  pub const DECIMALS: u8 = 2;

  /// `1x` leverage (`100`).
  pub const ONE_X: Self = Self(100);

  /// Creates a [`Leverage2`] from a raw `PRECISION_2` integer without range checking.
  #[inline]
  pub const fn new(raw: u32) -> Self {
    Self(raw)
  }

  /// Validates and creates a strictly positive [`Leverage2`] (`raw >= 1`).
  #[inline]
  pub const fn try_new(raw: u32) -> Result<Self, InvalidLeverageError> {
    if raw == 0 {
      Err(InvalidLeverageError::new(raw))
    } else {
      Ok(Self(raw))
    }
  }

  /// Returns the raw `PRECISION_2` integer (`1000` = `10x`).
  #[inline]
  pub const fn get(self) -> u32 {
    self.0
  }

  /// Converts to a human-scale [`Decimal`] multiple (for example, `1000` -> `10.00`).
  #[inline]
  pub fn to_decimal(self) -> Decimal {
    match Decimal::from_scaled_u64(u64::from(self.0), Self::DECIMALS) {
      Some(d) => d,
      None => unreachable!(),
    }
  }
}

impl From<u32> for Leverage2 {
  #[inline]
  fn from(raw: u32) -> Self {
    Self(raw)
  }
}

impl From<Leverage2> for u32 {
  #[inline]
  fn from(value: Leverage2) -> Self {
    value.0
  }
}

impl fmt::Display for Leverage2 {
  #[inline]
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    fmt::Display::fmt(&self.0, f)
  }
}

impl FromStr for Leverage2 {
  type Err = core::num::ParseIntError;

  #[inline]
  fn from_str(s: &str) -> Result<Self, core::num::ParseIntError> {
    s.parse::<u32>().map(Self)
  }
}

#[cfg(feature = "serde")]
const _: () = {
  use serde::{
    Deserialize, Deserializer, Serialize, Serializer,
    de::{Error as DeError, Visitor},
  };

  impl Serialize for Leverage2 {
    #[inline]
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
      serializer.serialize_u32(self.0)
    }
  }

  impl<'de> Deserialize<'de> for Leverage2 {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
      struct Leverage2Visitor;

      impl Visitor<'_> for Leverage2Visitor {
        type Value = Leverage2;

        fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
          formatter.write_str("a u32 PRECISION_2 leverage integer or decimal string")
        }

        fn visit_u64<E: DeError>(self, value: u64) -> Result<Self::Value, E> {
          u32::try_from(value)
            .map(Leverage2)
            .map_err(|_| E::custom(format_args!("Leverage2 out of range: {value}")))
        }

        fn visit_i64<E: DeError>(self, value: i64) -> Result<Self::Value, E> {
          u32::try_from(value)
            .map(Leverage2)
            .map_err(|_| E::custom(format_args!("Leverage2 out of range: {value}")))
        }

        fn visit_str<E: DeError>(self, value: &str) -> Result<Self::Value, E> {
          value
            .parse::<u32>()
            .map(Leverage2)
            .map_err(|_| E::custom(format_args!("invalid Leverage2 string `{value}`")))
        }
      }

      deserializer.deserialize_any(Leverage2Visitor)
    }
  }
};

/// Fixed-scale `1e4` basis-point / percentage parameter (`10_000` = `100%`, `100` = `1%`, `1` =
/// `0.01%`).
///
/// Used for `CloseIntent.closePercentage` (`1..=10_000`) and `PendingMarketOrderV2.percentage`.
#[derive(Debug, Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Default, View)]
#[view(view = copy, skip)]
#[repr(transparent)]
pub struct Bps4(u16);

impl Bps4 {
  /// Maximum valid percentage in `1e4` scale (`10_000` = `100%`).
  pub const MAX: u16 = 10_000;

  /// `0%` (`0`).
  pub const ZERO: Self = Self(0);

  /// `100%` (`10_000`).
  pub const FULL: Self = Self(Self::MAX);

  /// Creates a [`Bps4`] from a raw `u16` without bounds checking.
  #[inline]
  pub const fn new(raw: u16) -> Self {
    Self(raw)
  }

  /// Validates and creates a [`Bps4`] in `0..=10_000`.
  #[inline]
  pub const fn try_new(raw: u16) -> Result<Self, InvalidBpsError> {
    if raw > Self::MAX {
      Err(InvalidBpsError::new(raw))
    } else {
      Ok(Self(raw))
    }
  }

  /// Validates and creates a strictly positive [`Bps4`] in `1..=10_000` (required by
  /// `CloseIntent.closePercentage`).
  #[inline]
  pub const fn try_new_nonzero(raw: u16) -> Result<Self, InvalidBpsError> {
    if raw == 0 || raw > Self::MAX {
      Err(InvalidBpsError::new(raw))
    } else {
      Ok(Self(raw))
    }
  }

  /// Returns the raw `1e4`-scaled integer (`100` = `1%`, `10_000` = `100%`).
  #[inline]
  pub const fn get(self) -> u16 {
    self.0
  }

  /// Converts to a unitless fractional [`Decimal`] (`10_000` -> `1.0000`, `100` -> `0.0100`).
  #[inline]
  pub fn to_decimal_fraction(self) -> Decimal {
    match Decimal::from_scaled_u64(u64::from(self.0), 4) {
      Some(d) => d,
      None => unreachable!(),
    }
  }
}

impl From<u16> for Bps4 {
  #[inline]
  fn from(raw: u16) -> Self {
    Self(raw)
  }
}

impl From<Bps4> for u16 {
  #[inline]
  fn from(value: Bps4) -> Self {
    value.0
  }
}

impl fmt::Display for Bps4 {
  #[inline]
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    fmt::Display::fmt(&self.0, f)
  }
}

impl FromStr for Bps4 {
  type Err = core::num::ParseIntError;

  #[inline]
  fn from_str(s: &str) -> Result<Self, core::num::ParseIntError> {
    s.parse::<u16>().map(Self)
  }
}

#[cfg(feature = "serde")]
const _: () = {
  use serde::{
    Deserialize, Deserializer, Serialize, Serializer,
    de::{Error as DeError, Visitor},
  };

  impl Serialize for Bps4 {
    #[inline]
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
      serializer.serialize_u16(self.0)
    }
  }

  impl<'de> Deserialize<'de> for Bps4 {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
      struct Bps4Visitor;

      impl Visitor<'_> for Bps4Visitor {
        type Value = Bps4;

        fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
          formatter.write_str("a u16 1e4-scaled basis-point integer or decimal string")
        }

        fn visit_u64<E: DeError>(self, value: u64) -> Result<Self::Value, E> {
          u16::try_from(value)
            .map(Bps4)
            .map_err(|_| E::custom(format_args!("Bps4 out of range: {value}")))
        }

        fn visit_i64<E: DeError>(self, value: i64) -> Result<Self::Value, E> {
          u16::try_from(value)
            .map(Bps4)
            .map_err(|_| E::custom(format_args!("Bps4 out of range: {value}")))
        }

        fn visit_str<E: DeError>(self, value: &str) -> Result<Self::Value, E> {
          value
            .parse::<u16>()
            .map(Bps4)
            .map_err(|_| E::custom(format_args!("invalid Bps4 string `{value}`")))
        }
      }

      deserializer.deserialize_any(Bps4Visitor)
    }
  }
};

/// Signed 64-bit integer encoded as a quoted base-10 JSON string on the wire.
///
/// Required by `GET /v1/pairs` where live mainnet `totalOpenLimitOrders` emits negative quoted
/// integers (for example, `"-8835"` on `BTC-USD`).
#[derive(Debug, Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Default, View)]
#[view(view = copy, skip)]
#[repr(transparent)]
pub struct SignedStringI64(i64);

impl SignedStringI64 {
  /// Creates a [`SignedStringI64`] from its signed integer value.
  #[inline]
  pub const fn new(value: i64) -> Self {
    Self(value)
  }

  /// Returns the underlying `i64` value.
  #[inline]
  pub const fn get(self) -> i64 {
    self.0
  }

  /// Returns `true` if the value is strictly negative.
  #[inline]
  pub const fn is_negative(self) -> bool {
    self.0 < 0
  }
}

impl From<i64> for SignedStringI64 {
  #[inline]
  fn from(value: i64) -> Self {
    Self(value)
  }
}

impl From<SignedStringI64> for i64 {
  #[inline]
  fn from(value: SignedStringI64) -> Self {
    value.0
  }
}

impl fmt::Display for SignedStringI64 {
  #[inline]
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    fmt::Display::fmt(&self.0, f)
  }
}

impl FromStr for SignedStringI64 {
  type Err = core::num::ParseIntError;

  #[inline]
  fn from_str(s: &str) -> Result<Self, core::num::ParseIntError> {
    s.parse::<i64>().map(Self)
  }
}

#[cfg(feature = "serde")]
const _: () = {
  use serde::{
    Deserialize, Deserializer, Serialize, Serializer,
    de::{Error as DeError, Visitor},
  };

  impl Serialize for SignedStringI64 {
    #[inline]
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
      serializer.collect_str(&self.0)
    }
  }

  impl<'de> Deserialize<'de> for SignedStringI64 {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
      struct SignedStringI64Visitor;

      impl Visitor<'_> for SignedStringI64Visitor {
        type Value = SignedStringI64;

        fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
          formatter.write_str("a quoted signed 64-bit integer string or JSON integer")
        }

        fn visit_i64<E: DeError>(self, value: i64) -> Result<Self::Value, E> {
          Ok(SignedStringI64(value))
        }

        fn visit_u64<E: DeError>(self, value: u64) -> Result<Self::Value, E> {
          i64::try_from(value)
            .map(SignedStringI64)
            .map_err(|_| E::custom(format_args!("SignedStringI64 out of range: {value}")))
        }

        fn visit_str<E: DeError>(self, value: &str) -> Result<Self::Value, E> {
          value
            .parse::<i64>()
            .map(SignedStringI64)
            .map_err(|_| E::custom(format_args!("invalid SignedStringI64 string `{value}`")))
        }
      }

      deserializer.deserialize_any(SignedStringI64Visitor)
    }
  }
};

/// Unsigned 64-bit integer encoded as a quoted base-10 JSON string on the wire.
///
/// Used for subgraph-backed counters, group IDs, block numbers, and order IDs (`totalOpenTrades`,
/// `group.id`, `orderId`, `initiatedBlock`, `executedBlock`, `closeInitiated`).
#[derive(Debug, Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Default, View)]
#[view(view = copy, skip)]
#[repr(transparent)]
pub struct StringU64(u64);

impl StringU64 {
  /// Creates a [`StringU64`] from its unsigned integer value.
  #[inline]
  pub const fn new(value: u64) -> Self {
    Self(value)
  }

  /// Returns the underlying `u64` value.
  #[inline]
  pub const fn get(self) -> u64 {
    self.0
  }
}

impl From<u64> for StringU64 {
  #[inline]
  fn from(value: u64) -> Self {
    Self(value)
  }
}

impl From<StringU64> for u64 {
  #[inline]
  fn from(value: StringU64) -> Self {
    value.0
  }
}

impl fmt::Display for StringU64 {
  #[inline]
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    fmt::Display::fmt(&self.0, f)
  }
}

impl FromStr for StringU64 {
  type Err = core::num::ParseIntError;

  #[inline]
  fn from_str(s: &str) -> Result<Self, core::num::ParseIntError> {
    s.parse::<u64>().map(Self)
  }
}

#[cfg(feature = "serde")]
const _: () = {
  use serde::{
    Deserialize, Deserializer, Serialize, Serializer,
    de::{Error as DeError, Visitor},
  };

  impl Serialize for StringU64 {
    #[inline]
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
      serializer.collect_str(&self.0)
    }
  }

  impl<'de> Deserialize<'de> for StringU64 {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
      struct StringU64Visitor;

      impl Visitor<'_> for StringU64Visitor {
        type Value = StringU64;

        fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
          formatter.write_str("a quoted unsigned 64-bit integer string or JSON integer")
        }

        fn visit_u64<E: DeError>(self, value: u64) -> Result<Self::Value, E> {
          Ok(StringU64(value))
        }

        fn visit_i64<E: DeError>(self, value: i64) -> Result<Self::Value, E> {
          u64::try_from(value)
            .map(StringU64)
            .map_err(|_| E::custom(format_args!("StringU64 out of range: {value}")))
        }

        fn visit_str<E: DeError>(self, value: &str) -> Result<Self::Value, E> {
          value
            .parse::<u64>()
            .map(StringU64)
            .map_err(|_| E::custom(format_args!("invalid StringU64 string `{value}`")))
        }
      }

      deserializer.deserialize_any(StringU64Visitor)
    }
  }
};

/// Signed 128-bit integer encoded as a quoted base-10 JSON string on the wire.
///
/// Used for raw subgraph fixed-point accumulator fields (`usageFeeP`, `utilizationThresholdP`,
/// `curRollover`, `lastFundingRate`) whose raw scaled magnitudes may be signed or exceed `i64`.
#[derive(Debug, Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Default, View)]
#[view(view = copy, skip)]
#[repr(transparent)]
pub struct StringI128(i128);

impl StringI128 {
  /// Creates a [`StringI128`] from its signed 128-bit integer value.
  #[inline]
  pub const fn new(value: i128) -> Self {
    Self(value)
  }

  /// Returns the underlying `i128` value.
  #[inline]
  pub const fn get(self) -> i128 {
    self.0
  }

  /// Returns `true` if the value is strictly negative.
  #[inline]
  pub const fn is_negative(self) -> bool {
    self.0 < 0
  }
}

impl From<i128> for StringI128 {
  #[inline]
  fn from(value: i128) -> Self {
    Self(value)
  }
}

impl From<StringI128> for i128 {
  #[inline]
  fn from(value: StringI128) -> Self {
    value.0
  }
}

impl fmt::Display for StringI128 {
  #[inline]
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    fmt::Display::fmt(&self.0, f)
  }
}

impl FromStr for StringI128 {
  type Err = core::num::ParseIntError;

  #[inline]
  fn from_str(s: &str) -> Result<Self, core::num::ParseIntError> {
    s.parse::<i128>().map(Self)
  }
}

#[cfg(feature = "serde")]
const _: () = {
  use serde::{
    Deserialize, Deserializer, Serialize, Serializer,
    de::{Error as DeError, Visitor},
  };

  impl Serialize for StringI128 {
    #[inline]
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
      serializer.collect_str(&self.0)
    }
  }

  impl<'de> Deserialize<'de> for StringI128 {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
      struct StringI128Visitor;

      impl Visitor<'_> for StringI128Visitor {
        type Value = StringI128;

        fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
          formatter.write_str("a quoted signed 128-bit integer string or JSON integer")
        }

        fn visit_i64<E: DeError>(self, value: i64) -> Result<Self::Value, E> {
          Ok(StringI128(i128::from(value)))
        }

        fn visit_u64<E: DeError>(self, value: u64) -> Result<Self::Value, E> {
          Ok(StringI128(i128::from(value)))
        }

        fn visit_i128<E: DeError>(self, value: i128) -> Result<Self::Value, E> {
          Ok(StringI128(value))
        }

        fn visit_u128<E: DeError>(self, value: u128) -> Result<Self::Value, E> {
          i128::try_from(value)
            .map(StringI128)
            .map_err(|_| E::custom(format_args!("StringI128 out of range: {value}")))
        }

        fn visit_str<E: DeError>(self, value: &str) -> Result<Self::Value, E> {
          value
            .parse::<i128>()
            .map(StringI128)
            .map_err(|_| E::custom(format_args!("invalid StringI128 string `{value}`")))
        }
      }

      deserializer.deserialize_any(StringI128Visitor)
    }
  }
};
