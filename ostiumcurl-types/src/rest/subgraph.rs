//! Direct GraphQL subgraph request and response models (`POST /v1/subgraph/gn`).

// `packvec::Utf8Bytes` has immutable `Eq`/`Ord`/`Hash`; its internal `UnsafeCell` is layout-only.
#![allow(clippy::mutable_key_type)]

use std::collections::BTreeMap;

#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};
use vitrina::View;

use crate::{ThinVec, Utf8Bytes, error::JsonValue};

/// GraphQL query request body for `POST /v1/subgraph/gn` (and direct Ormilabs subgraph endpoints).
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(new(attrs(inline)), with(attrs(inline)), get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct SubgraphRequest {
  /// GraphQL query document string.
  #[view(new(into), get(const = false))]
  query: Utf8Bytes,
  /// Optional GraphQL variables object.
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  variables: Option<BTreeMap<Utf8Bytes, JsonValue>>,
  /// Optional GraphQL operation name when `query` contains multiple named operations.
  #[view(option, default(value = None), get(const = false))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  operation_name: Option<Utf8Bytes>,
}

/// Source location inside a GraphQL query reported by [`SubgraphGraphQlError`].
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct SubgraphErrorLocation {
  /// 1-based line number in the query document.
  line: u32,
  /// 1-based column number in the query document.
  column: u32,
}

/// Single GraphQL error item inside [`SubgraphResponse::errors`].
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct SubgraphGraphQlError {
  /// Human-readable GraphQL error message.
  #[view(get(const = false))]
  message: Utf8Bytes,
  /// Optional query source locations.
  #[view(get(const = false))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  locations: Option<ThinVec<SubgraphErrorLocation>>,
  /// Optional response field path segments (strings or numeric array indices).
  #[view(get(const = false))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  path: Option<ThinVec<JsonValue>>,
  /// Optional vendor error extensions object.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  extensions: Option<JsonValue>,
}

/// Generic GraphQL response envelope returned by `POST /v1/subgraph/gn`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(
  feature = "serde",
  serde(rename_all = "camelCase", bound(deserialize = "T: Deserialize<'de>"))
)]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct SubgraphResponse<T> {
  /// Typed GraphQL `data` payload when execution produced data.
  #[view(get(by = as_ref))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  data: Option<T>,
  /// Optional GraphQL error list.
  #[view(get(const = false))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  errors: Option<ThinVec<SubgraphGraphQlError>>,
}

impl<T> SubgraphResponse<T> {
  /// Returns `true` if the response contains one or more GraphQL errors.
  #[inline]
  pub fn has_errors(&self) -> bool {
    self.errors.as_ref().is_some_and(|errs| !errs.is_empty())
  }

  /// Consumes the envelope and returns `(data, errors)`.
  #[inline]
  pub fn into_parts(self) -> (Option<T>, Option<ThinVec<SubgraphGraphQlError>>) {
    (self.data, self.errors)
  }
}
