//! Transport-blind host-pinned Ostium gasless onboarding (`POST /v1/onboard`) and order intent
//! execution (`POST /v1/orders`) operations.

use ostiumcurl_types::{
  HexBytes, Utf8Bytes,
  rest::orders::{
    OnboardRequest, OnboardResponse, OrderIntentPayload, OrderIntentRequest, OrderIntentResponse,
  },
};
use tidecurl_utils::{EncodedBody, HttpMethod, JsonCodec};
use vitrina::View;

use crate::{
  error::{DecodeError, EncodeError},
  http::operation::{AuthRequirement, EncodedRequest, HttpOperation, decode_ostium_json},
  network::EndpointHost,
  rate_limit::RateLimitBucket,
};

/// Submits an atomic gasless delegation and/or Arbitrum One USDC permit batch
/// (`POST /v1/onboard`).
///
/// Strictly host-pinned to the matching chain host (`EncodedRequest::pinned_chain ==
/// Some(request.chain_id())`) and rejects `permit` payloads targeting Arbitrum Sepolia.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
pub struct PostOnboard {
  /// Signed onboarding request body.
  request: OnboardRequest,
}

impl From<OnboardRequest> for PostOnboard {
  #[inline]
  fn from(request: OnboardRequest) -> Self {
    Self { request }
  }
}

impl HttpOperation for PostOnboard {
  type Response = OnboardResponse;

  fn encode<C: JsonCodec>(&self, codec: &C) -> Result<EncodedRequest, EncodeError> {
    if !self.request.has_action() {
      return Err(EncodeError::InvalidParameter(Utf8Bytes::from_static(
        "onboard request must supply at least one of delegation or permit",
      )));
    }
    let chain_id = self.request.chain_id();
    if let Some(delegation) = self.request.delegation() {
      let expected = chain_id.atomic_trading_contract();
      if delegation.delegate() != expected {
        return Err(EncodeError::InvalidParameter(Utf8Bytes::from_static(
          "onboard delegation delegate must match chain OstiumAtomicTrading address",
        )));
      }
    }
    if let Some(permit) = self.request.permit() {
      if !chain_id.supports_usdc_permit() {
        return Err(EncodeError::PermitUnsupportedOnChain(chain_id));
      }
      HexBytes::validate_str(permit.signature().as_str())?;
    }
    let bytes = codec.encode_vec(&self.request)?;
    Ok(EncodedRequest::new(
      EndpointHost::BuilderRest,
      Some(chain_id),
      HttpMethod::Post,
      Utf8Bytes::from_static("/v1/onboard"),
      EncodedBody::Json(bytes),
      AuthRequirement::Eip712Signed,
      RateLimitBucket::Onboard,
      1,
      false,
    ))
  }

  fn decode<C: JsonCodec>(
    &self,
    status: u16,
    body: &[u8],
    codec: &C,
  ) -> Result<Self::Response, DecodeError> {
    decode_ostium_json(status, body, codec)
  }
}

/// Submits a gasless EIP-712 order intent (`open`, `close`, or `removeCollateral`) to
/// `POST /v1/orders`.
///
/// Strictly host-pinned to the matching chain host. Note that HTTP `200` does NOT imply fill —
/// always inspect [`OrderIntentResponse::is_filled`].
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
pub struct PostOrderIntent {
  /// Signed order intent request body.
  request: OrderIntentRequest,
}

impl From<OrderIntentRequest> for PostOrderIntent {
  #[inline]
  fn from(request: OrderIntentRequest) -> Self {
    Self { request }
  }
}

impl HttpOperation for PostOrderIntent {
  type Response = OrderIntentResponse;

  fn encode<C: JsonCodec>(&self, codec: &C) -> Result<EncodedRequest, EncodeError> {
    match self.request.intent() {
      OrderIntentPayload::Open(open) => {
        open.validate_api_bounds()?;
        if open.builder().is_zero() && open.builder_fee() != 0 {
          return Err(EncodeError::InvalidParameter(Utf8Bytes::from_static(
            "open intent builder_fee must be zero when builder is zero address",
          )));
        }
      }
      OrderIntentPayload::Close(close) => {
        close.validate_api_bounds()?;
      }
      OrderIntentPayload::RemoveCollateral(rm) => {
        rm.validate_api_bounds()?;
      }
      _ => {}
    }
    HexBytes::validate_str(self.request.signature().as_str())?;
    let bytes = codec.encode_vec(&self.request)?;
    Ok(EncodedRequest::new(
      EndpointHost::BuilderRest,
      Some(self.request.chain_id()),
      HttpMethod::Post,
      Utf8Bytes::from_static("/v1/orders"),
      EncodedBody::Json(bytes),
      AuthRequirement::Eip712Signed,
      RateLimitBucket::GeneralRest,
      1,
      false,
    ))
  }

  fn decode<C: JsonCodec>(
    &self,
    status: u16,
    body: &[u8],
    codec: &C,
  ) -> Result<Self::Response, DecodeError> {
    decode_ostium_json(status, body, codec)
  }
}
