# Changelog

All notable changes to this crate are documented here. The project follows semantic versioning;
before 1.0, a minor bump (0.x to 0.y) signals a breaking change.

New entries go under `## Unreleased`. A release renames that section to `## X.Y.Z (YYYY-MM-DD)` and
opens a new, empty `## Unreleased` above it. `ci/changelog.sh` checks this structure on every pull
request, and `release.yml` publishes the released section as the GitHub Release notes.

## Unreleased

### Added

- Initialize the three-crate `ostiumcurl` workspace (`ostiumcurl-types`, `ostiumcurl-proto`, `ostiumcurl`) and CI workflows.
- Implement Layer 0 `ostiumcurl-types` (`no_std` with independent `alloc` and `std` feature tiers, `serde` and `strict-serde` codecs, native `packvec` `ThinVec<T>` and `Utf8Bytes`, lossless `Decimal`, precision-scaled Solidity types `Uint256`/`Price18`/`UsdcAmount6`/`Leverage2`/`Bps4`, EVM hex primitives, closed and open enums including `AssetGroup` and `CancelReason`, Builder REST/subgraph/legacy models, WebSocket `/v1/prices/stream` frames with out-of-order key buffering, and Arbitrum contract ABI parameter structs).
