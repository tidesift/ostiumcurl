//! Validated Ostium Builder REST, WebSocket price stream, and legacy metadata endpoint
//! configuration built on `tidecurl_utils::ValidatedEndpoint`.

use std::string::String;

use ostiumcurl_types::{ChainId, Utf8Bytes, ws::WsPriceStreamQuery};
use tidecurl_utils::{ValidatedEndpoint, utf8_from_string};
use vitrina::View;

use crate::{
  error::{EndpointConfigError, EndpointUrlField},
  network::EndpointHost,
};

fn validate_rest(
  field: EndpointUrlField,
  raw: &str,
) -> Result<ValidatedEndpoint, EndpointConfigError> {
  ValidatedEndpoint::parse_http_base(raw).map_err(|reason| EndpointConfigError::new(field, reason))
}

fn validate_ws(
  field: EndpointUrlField,
  raw: &str,
) -> Result<ValidatedEndpoint, EndpointConfigError> {
  ValidatedEndpoint::parse_ws(raw).map_err(|reason| EndpointConfigError::new(field, reason))
}

/// Optional per-host URL overrides used to construct [`Endpoints`].
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(attrs(inline)))]
pub struct EndpointOptions {
  /// Target Arbitrum chain (`ArbitrumOne` = prod host, `ArbitrumSepolia` = stage host).
  #[view(get(const), with(attrs(inline)))]
  chain_id: ChainId,
  /// Optional override for the Builder REST API base URL.
  #[view(option, skip(ref, ref_mut), with(into, attrs(inline)))]
  builder_rest_url: Option<String>,
  /// Optional override for the Builder WebSocket price stream URL.
  #[view(option, skip(ref, ref_mut), with(into, attrs(inline)))]
  builder_ws_url: Option<String>,
  /// Optional override for the legacy metadata backend base URL.
  #[view(option, skip(ref, ref_mut), with(into, attrs(inline)))]
  legacy_metadata_url: Option<String>,
}

impl Default for EndpointOptions {
  #[inline]
  fn default() -> Self {
    Self::official(ChainId::ArbitrumOne)
  }
}

impl EndpointOptions {
  /// Creates options targeting canonical Ostium URLs for `chain_id`.
  #[inline]
  pub const fn official(chain_id: ChainId) -> Self {
    Self {
      chain_id,
      builder_rest_url: None,
      builder_ws_url: None,
      legacy_metadata_url: None,
    }
  }

  /// Validates all overrides and constructs resolved [`Endpoints`].
  #[inline]
  pub fn resolve(&self) -> Result<Endpoints, EndpointConfigError> {
    Endpoints::from_options(self)
  }
}

/// Validated multi-host base URLs for Ostium Builder REST, WebSocket price stream, and legacy
/// metadata services.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Endpoints {
  chain_id: ChainId,
  builder_rest: ValidatedEndpoint,
  builder_ws: ValidatedEndpoint,
  legacy_metadata: ValidatedEndpoint,
}

impl Endpoints {
  /// Returns canonical Arbitrum One mainnet (`42161`) endpoints.
  #[inline]
  pub fn mainnet() -> Self {
    Self::for_chain(ChainId::ArbitrumOne)
  }

  /// Returns canonical Arbitrum Sepolia testnet (`421614`) endpoints.
  #[inline]
  pub fn testnet() -> Self {
    Self::for_chain(ChainId::ArbitrumSepolia)
  }

  /// Returns canonical Ostium endpoints for `chain_id`.
  pub fn for_chain(chain_id: ChainId) -> Self {
    Self {
      chain_id,
      builder_rest: ValidatedEndpoint::parse_http_base(
        EndpointHost::BuilderRest.default_url(chain_id),
      )
      .expect("canonical Builder REST URL is valid"),
      builder_ws: ValidatedEndpoint::parse_ws(EndpointHost::BuilderWs.default_url(chain_id))
        .expect("canonical Builder WS URL is valid"),
      legacy_metadata: ValidatedEndpoint::parse_http_base(
        EndpointHost::LegacyMetadata.default_url(chain_id),
      )
      .expect("canonical legacy metadata URL is valid"),
    }
  }

  /// Validates and constructs [`Endpoints`] from [`EndpointOptions`].
  pub fn from_options(options: &EndpointOptions) -> Result<Self, EndpointConfigError> {
    let chain_id = options.chain_id();
    let builder_rest = match options.builder_rest_url() {
      Some(url) => validate_rest(EndpointUrlField::BuilderRest, url)?,
      None => validate_rest(
        EndpointUrlField::BuilderRest,
        EndpointHost::BuilderRest.default_url(chain_id),
      )?,
    };
    let builder_ws = match options.builder_ws_url() {
      Some(url) => validate_ws(EndpointUrlField::BuilderWs, url)?,
      None => validate_ws(
        EndpointUrlField::BuilderWs,
        EndpointHost::BuilderWs.default_url(chain_id),
      )?,
    };
    let legacy_metadata = match options.legacy_metadata_url() {
      Some(url) => validate_rest(EndpointUrlField::LegacyMetadata, url)?,
      None => validate_rest(
        EndpointUrlField::LegacyMetadata,
        EndpointHost::LegacyMetadata.default_url(chain_id),
      )?,
    };
    Ok(Self {
      chain_id,
      builder_rest,
      builder_ws,
      legacy_metadata,
    })
  }

  /// Returns the Arbitrum [`ChainId`] pinned to this [`Endpoints`] instance.
  #[inline]
  pub const fn chain_id(&self) -> ChainId {
    self.chain_id
  }

  /// Returns the validated endpoint for `host`.
  #[inline]
  pub const fn endpoint_for(&self, host: EndpointHost) -> &ValidatedEndpoint {
    match host {
      EndpointHost::BuilderRest => &self.builder_rest,
      EndpointHost::BuilderWs => &self.builder_ws,
      EndpointHost::LegacyMetadata => &self.legacy_metadata,
    }
  }

  /// Returns the normalized base URL string for `host`.
  #[inline]
  pub fn base_url_for(&self, host: EndpointHost) -> &str {
    self.endpoint_for(host).as_str()
  }

  /// Joins the validated base URL for `host` with a relative `path_and_query`.
  #[inline]
  pub fn resolve_url(&self, host: EndpointHost, path_and_query: &str) -> Utf8Bytes {
    self.endpoint_for(host).join_path_and_query(path_and_query)
  }

  /// Builds the full WebSocket price stream URL with any optional `?pairs=...` filter from
  /// `query`.
  pub fn ws_price_stream_url(&self, query: &WsPriceStreamQuery) -> Utf8Bytes {
    let base = self.builder_ws.as_str();
    if query.pairs().is_empty() {
      return Utf8Bytes::copy_from_str(base);
    }
    let sep = if base.contains('?') { '&' } else { '?' };
    let mut out = String::with_capacity(base.len().saturating_add(32));
    out.push_str(base);
    out.push(sep);
    out.push_str("pairs=");
    for (idx, pair) in query.pairs().iter().enumerate() {
      if idx > 0 {
        out.push(',');
      }
      out.push_str(pair.as_str());
    }
    utf8_from_string(out)
  }
}

impl Default for Endpoints {
  #[inline]
  fn default() -> Self {
    Self::mainnet()
  }
}
