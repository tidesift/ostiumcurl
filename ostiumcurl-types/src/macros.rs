macro_rules! closed_str_enum_impls {
  ($name:ident, $err:ty) => {
    impl TryFrom<&str> for $name {
      type Error = $err;

      #[inline]
      fn try_from(s: &str) -> Result<Self, $err> {
        Self::from_str_inner(s)
      }
    }

    impl TryFrom<crate::Utf8Bytes> for $name {
      type Error = $err;

      #[inline]
      fn try_from(s: crate::Utf8Bytes) -> Result<Self, $err> {
        Self::from_str_inner(s.as_str())
      }
    }

    #[cfg(any(feature = "std", feature = "alloc"))]
    #[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
    impl TryFrom<std::string::String> for $name {
      type Error = $err;

      #[inline]
      fn try_from(s: std::string::String) -> Result<Self, $err> {
        Self::from_str_inner(s.as_str())
      }
    }

    impl core::str::FromStr for $name {
      type Err = $err;

      #[inline]
      fn from_str(s: &str) -> Result<Self, $err> {
        Self::from_str_inner(s)
      }
    }

    impl AsRef<str> for $name {
      #[inline]
      fn as_ref(&self) -> &str {
        self.as_str()
      }
    }

    impl PartialEq<str> for $name {
      #[inline]
      fn eq(&self, other: &str) -> bool {
        self.as_str() == other
      }
    }

    impl PartialEq<&str> for $name {
      #[inline]
      fn eq(&self, other: &&str) -> bool {
        self.as_str() == *other
      }
    }

    impl PartialEq<$name> for str {
      #[inline]
      fn eq(&self, other: &$name) -> bool {
        other.as_str() == self
      }
    }

    impl PartialEq<$name> for &str {
      #[inline]
      fn eq(&self, other: &$name) -> bool {
        other.as_str() == *self
      }
    }
  };
}

macro_rules! fixed_hex_bytes_newtype {
  (
    $(#[$meta:meta])*
    $name:ident,
    $len:literal,
    $expecting:literal
  ) => {
    $(#[$meta])*
    #[derive(Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, vitrina::View)]
    #[view(view = copy, skip)]
    #[repr(transparent)]
    pub struct $name([u8; $len]);

    impl $name {
      /// All-zero byte array constant.
      pub const ZERO: Self = Self([0_u8; $len]);

      /// Fixed byte length (`N` bytes, `2 * N` hex characters).
      pub const LEN: usize = $len;

      /// Creates a value from its raw fixed-length byte array.
      #[inline]
      pub const fn new(bytes: [u8; $len]) -> Self {
        Self(bytes)
      }

      /// Returns a reference to the underlying byte array.
      #[inline]
      pub const fn as_bytes(&self) -> &[u8; $len] {
        &self.0
      }

      /// Consumes `self` and returns the underlying byte array.
      #[inline]
      pub const fn into_bytes(self) -> [u8; $len] {
        self.0
      }

      /// Returns `true` if every byte is `0`.
      #[inline]
      pub const fn is_zero(&self) -> bool {
        let mut i = 0;
        while i < $len {
          if self.0[i] != 0 {
            return false;
          }
          i += 1;
        }
        true
      }

      /// Parses a `0x`-prefixed fixed-length hexadecimal string without allocating.
      pub const fn from_hex(s: &str) -> Result<Self, crate::error::InvalidHexError> {
        match crate::ids::parse_fixed_hex::<$len>(s) {
          Ok(bytes) => Ok(Self(bytes)),
          Err(err) => Err(err),
        }
      }

      /// Formats `self` into a lowercase `0x`-prefixed hexadecimal byte buffer.
      #[inline]
      const fn to_hex_buf(&self) -> [u8; 2 + 2 * $len] {
        const HEX: &[u8; 16] = b"0123456789abcdef";
        let mut out = [0_u8; 2 + 2 * $len];
        out[0] = b'0';
        out[1] = b'x';
        let mut i = 0;
        while i < $len {
          let b = self.0[i];
          out[2 + 2 * i] = HEX[(b >> 4) as usize];
          out[2 + 2 * i + 1] = HEX[(b & 0x0f) as usize];
          i += 1;
        }
        out
      }
    }

    impl Default for $name {
      #[inline]
      fn default() -> Self {
        Self::ZERO
      }
    }

    impl From<[u8; $len]> for $name {
      #[inline]
      fn from(bytes: [u8; $len]) -> Self {
        Self(bytes)
      }
    }

    impl From<$name> for [u8; $len] {
      #[inline]
      fn from(value: $name) -> Self {
        value.0
      }
    }

    impl AsRef<[u8]> for $name {
      #[inline]
      fn as_ref(&self) -> &[u8] {
        &self.0
      }
    }

    impl core::fmt::Display for $name {
      fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        let buf = self.to_hex_buf();
        match core::str::from_utf8(&buf) {
          Ok(s) => f.write_str(s),
          Err(_) => unreachable!(),
        }
      }
    }

    impl core::fmt::Debug for $name {
      fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.write_str(concat!(stringify!($name), "("))?;
        core::fmt::Display::fmt(self, f)?;
        f.write_str(")")
      }
    }

    impl core::str::FromStr for $name {
      type Err = crate::error::InvalidHexError;

      #[inline]
      fn from_str(s: &str) -> Result<Self, crate::error::InvalidHexError> {
        Self::from_hex(s)
      }
    }

    impl TryFrom<&str> for $name {
      type Error = crate::error::InvalidHexError;

      #[inline]
      fn try_from(s: &str) -> Result<Self, crate::error::InvalidHexError> {
        Self::from_hex(s)
      }
    }

    impl TryFrom<crate::Utf8Bytes> for $name {
      type Error = crate::error::InvalidHexError;

      #[inline]
      fn try_from(s: crate::Utf8Bytes) -> Result<Self, crate::error::InvalidHexError> {
        Self::from_hex(s.as_str())
      }
    }

    #[cfg(any(feature = "std", feature = "alloc"))]
    #[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
    impl TryFrom<std::string::String> for $name {
      type Error = crate::error::InvalidHexError;

      #[inline]
      fn try_from(s: std::string::String) -> Result<Self, crate::error::InvalidHexError> {
        Self::from_hex(s.as_str())
      }
    }

    #[cfg(feature = "serde")]
    const _: () = {
      use serde::{
        Deserialize, Deserializer, Serialize, Serializer,
        de::{Error as DeError, Visitor},
      };

      impl Serialize for $name {
        #[inline]
        fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
        where
          S: Serializer,
        {
          let buf = self.to_hex_buf();
          match core::str::from_utf8(&buf) {
            Ok(s) => serializer.serialize_str(s),
            Err(_) => unreachable!(),
          }
        }
      }

      impl<'de> Deserialize<'de> for $name {
        fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
        where
          D: Deserializer<'de>,
        {
          struct HexVisitor;

          impl Visitor<'_> for HexVisitor {
            type Value = $name;

            fn expecting(&self, formatter: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
              formatter.write_str($expecting)
            }

            fn visit_str<E: DeError>(self, value: &str) -> Result<Self::Value, E> {
              $name::from_hex(value).map_err(E::custom)
            }
          }

          deserializer.deserialize_str(HexVisitor)
        }
      }
    };
  };
}

#[cfg(any(feature = "std", feature = "alloc"))]
macro_rules! string_id_newtype {
  (
    $(#[$meta:meta])*
    $name:ident
  ) => {
    $(#[$meta])*
    #[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
    #[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Default, vitrina::View)]
    #[view(skip)]
    #[repr(transparent)]
    #[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
    #[cfg_attr(feature = "serde", serde(transparent))]
    pub struct $name(crate::Utf8Bytes);

    impl $name {
      /// Creates a value from its underlying [`crate::Utf8Bytes`].
      #[inline]
      pub const fn new(value: crate::Utf8Bytes) -> Self {
        Self(value)
      }

      /// Borrows a `'static` string slice without copying or allocating.
      #[inline]
      pub const fn from_static(s: &'static str) -> Self {
        Self(crate::Utf8Bytes::from_static(s))
      }

      /// Returns the underlying string slice.
      #[inline]
      pub fn as_str(&self) -> &str {
        self.0.as_str()
      }

      /// Consumes `self` and returns the inner [`crate::Utf8Bytes`].
      #[inline]
      pub fn into_inner(self) -> crate::Utf8Bytes {
        self.0
      }
    }

    impl core::ops::Deref for $name {
      type Target = str;

      #[inline]
      fn deref(&self) -> &Self::Target {
        self.0.as_str()
      }
    }

    impl AsRef<str> for $name {
      #[inline]
      fn as_ref(&self) -> &str {
        self.0.as_str()
      }
    }

    impl core::borrow::Borrow<str> for $name {
      #[inline]
      fn borrow(&self) -> &str {
        self.0.as_str()
      }
    }

    impl core::fmt::Display for $name {
      #[inline]
      fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.write_str(self.0.as_str())
      }
    }

    impl From<crate::Utf8Bytes> for $name {
      #[inline]
      fn from(value: crate::Utf8Bytes) -> Self {
        Self(value)
      }
    }

    impl From<$name> for crate::Utf8Bytes {
      #[inline]
      fn from(value: $name) -> Self {
        value.0
      }
    }

    impl From<&str> for $name {
      #[inline]
      fn from(s: &str) -> Self {
        Self(crate::Utf8Bytes::copy_from_str(s))
      }
    }

    impl From<std::string::String> for $name {
      #[inline]
      fn from(s: std::string::String) -> Self {
        Self(crate::utf8_from_string(s))
      }
    }

    impl core::str::FromStr for $name {
      type Err = core::convert::Infallible;

      #[inline]
      fn from_str(s: &str) -> Result<Self, core::convert::Infallible> {
        Ok(Self::from(s))
      }
    }

    impl PartialEq<str> for $name {
      #[inline]
      fn eq(&self, other: &str) -> bool {
        self.0 == other
      }
    }

    impl PartialEq<&str> for $name {
      #[inline]
      fn eq(&self, other: &&str) -> bool {
        self.0 == *other
      }
    }

    impl PartialEq<$name> for str {
      #[inline]
      fn eq(&self, other: &$name) -> bool {
        other.0 == self
      }
    }

    impl PartialEq<$name> for &str {
      #[inline]
      fn eq(&self, other: &$name) -> bool {
        other.0 == *self
      }
    }
  };
}

#[cfg(any(feature = "std", feature = "alloc"))]
macro_rules! open_str_enum_impls {
  ($name:ident, $expecting:literal) => {
    impl core::fmt::Display for $name {
      #[inline]
      fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.write_str(self.as_str())
      }
    }

    impl AsRef<str> for $name {
      #[inline]
      fn as_ref(&self) -> &str {
        self.as_str()
      }
    }

    impl From<&str> for $name {
      #[inline]
      fn from(s: &str) -> Self {
        if let Some(known) = Self::from_known_str(s) {
          return known;
        }
        Self::Other(crate::Utf8Bytes::copy_from_str(s))
      }
    }

    impl From<crate::Utf8Bytes> for $name {
      #[inline]
      fn from(s: crate::Utf8Bytes) -> Self {
        if let Some(known) = Self::from_known_str(s.as_str()) {
          return known;
        }
        Self::Other(s)
      }
    }

    impl From<std::string::String> for $name {
      #[inline]
      fn from(s: std::string::String) -> Self {
        if let Some(known) = Self::from_known_str(s.as_str()) {
          return known;
        }
        Self::Other(crate::utf8_from_string(s))
      }
    }

    impl core::str::FromStr for $name {
      type Err = core::convert::Infallible;

      #[inline]
      fn from_str(s: &str) -> Result<Self, core::convert::Infallible> {
        Ok(Self::from(s))
      }
    }

    impl PartialEq<str> for $name {
      #[inline]
      fn eq(&self, other: &str) -> bool {
        self.as_str() == other
      }
    }

    impl PartialEq<&str> for $name {
      #[inline]
      fn eq(&self, other: &&str) -> bool {
        self.as_str() == *other
      }
    }

    impl PartialEq<$name> for str {
      #[inline]
      fn eq(&self, other: &$name) -> bool {
        other.as_str() == self
      }
    }

    impl PartialEq<$name> for &str {
      #[inline]
      fn eq(&self, other: &$name) -> bool {
        other.as_str() == *self
      }
    }

    #[cfg(feature = "serde")]
    const _: () = {
      use serde::{
        Deserialize, Deserializer, Serialize, Serializer,
        de::{Error, Visitor},
      };

      impl Serialize for $name {
        #[inline]
        fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
        where
          S: Serializer,
        {
          serializer.serialize_str(self.as_str())
        }
      }

      impl<'de> Deserialize<'de> for $name {
        fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
        where
          D: Deserializer<'de>,
        {
          struct EnumVisitor;

          impl Visitor<'_> for EnumVisitor {
            type Value = $name;

            fn expecting(&self, formatter: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
              formatter.write_str($expecting)
            }

            fn visit_str<E>(self, value: &str) -> Result<Self::Value, E>
            where
              E: Error,
            {
              #[cfg(feature = "strict-serde")]
              {
                $name::from_known_str(value).ok_or_else(|| {
                  Error::custom(format_args!("unknown variant `{value}` for {}", $expecting))
                })
              }
              #[cfg(not(feature = "strict-serde"))]
              {
                Ok($name::from(value))
              }
            }

            fn visit_string<E>(self, value: std::string::String) -> Result<Self::Value, E>
            where
              E: Error,
            {
              #[cfg(feature = "strict-serde")]
              {
                $name::from_known_str(value.as_str()).ok_or_else(|| {
                  Error::custom(format_args!("unknown variant `{value}` for {}", $expecting))
                })
              }
              #[cfg(not(feature = "strict-serde"))]
              {
                Ok($name::from(value))
              }
            }
          }

          deserializer.deserialize_string(EnumVisitor)
        }
      }
    };
  };
}
