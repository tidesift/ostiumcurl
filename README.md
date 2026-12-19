<div align="center">

<h1>ostiumcurl</h1>

[![GitHub][github-badge]][github-url]
[![Crates.io][crates-badge]][crates-url]
[![Docs.rs][docs-badge]][docs-url]
[![CI][ci-badge]][ci-url]
[![Coverage][codecov-badge]][codecov-url]
[![License][license-badge]](#license)

**A Sans-I/O Ostium API client family for Rust.**

Pure `no_std` wire data models, transport-blind Builder REST/WS & Arbitrum contract ABI protocol cores, pluggable HTTP & WebSocket drivers, and an optional CLI.

</div>

---

## Introduction

`ostiumcurl` splits Ostium's wire models and protocol logic from I/O using a flat three-crate Sans-I/O
workspace architecture covering RWA-first perpetuals (stocks, crypto, FX, ETFs, indices, commodities), market-hours schedules, dynamic price-impact quotes, BuilderFee intents, and Arbitrum contract codecs:

| Crate | Role |
|-------|------|
| [`ostiumcurl`] | Umbrella facade re-exporting `ostiumcurl-types`, `ostiumcurl-proto`, and optional `tidecurl-transport` sync/async HTTP (`ureq` / `reqwest`) and `/v1/prices/stream` WebSocket (`tungstenite` / `tokio-tungstenite`) clients |
| [`ostiumcurl-proto`] | Transport-blind Sans-I/O protocol core (Builder REST/WS codecs, Arbitrum contract ABI / calldata builders, gasless EIP-712 intent signing, and subgraph query helpers) |
| [`ostiumcurl-types`] | Pure `no_std` wire data models and `serde` / `strict-serde` codecs for Ostium's REST and WebSocket APIs |

## Status

**Pre-release (`0.0.1`).** Under active development; the public API may change before `1.0`.

## MSRV

MSRV: **1.95** (Edition 2024). The MSRV may be raised in a minor release.

## Disclaimer

This project is an independent, unofficial open-source SDK developed by the TideSift Authors. It is not affiliated with, endorsed by, sponsored by, or officially connected to Ostium or any of its affiliates. All product names, trademarks, and registered trademarks are the property of their respective owners.

This software is provided "as is" and "as available", without warranty of any kind, express or implied, including but not limited to warranties of merchantability, fitness for a particular purpose, accuracy, reliability, or uninterrupted operation.

Digital asset, perpetual futures, and derivatives trading involve substantial risk of loss and are not suitable for every user. You are solely responsible for your API credentials, private keys, trading strategies, order execution, risk management, and compliance with Ostium's terms of service and applicable laws and regulations in your jurisdiction. Test thoroughly on testnet (where available) or with small amounts before using real funds.

Nothing in this repository constitutes financial, investment, legal, or tax advice. To the maximum extent permitted by applicable law, the authors and contributors shall not be liable for any direct, indirect, incidental, special, consequential, or punitive damages, including trading losses, missed executions, liquidations, or loss of funds or data, arising out of or in connection with the use of or inability to use this software, even if advised of the possibility of such damages.

## License

`ostiumcurl` is under the terms of both the MIT license and the Apache License (Version 2.0).

See [LICENSE-APACHE](LICENSE-APACHE), [LICENSE-MIT](LICENSE-MIT) for details.

Copyright (c) 2026 TideSift Authors.

[`ostiumcurl`]: https://crates.io/crates/ostiumcurl
[`ostiumcurl-proto`]: https://crates.io/crates/ostiumcurl-proto
[`ostiumcurl-types`]: https://crates.io/crates/ostiumcurl-types
[github-badge]: https://img.shields.io/badge/github-tidesift%2Fostiumcurl-7C2D12?style=flat-square&logo=github&logoColor=FB923C&labelColor=1B120D
[crates-badge]: https://img.shields.io/crates/v/ostiumcurl?style=flat-square&logo=rust&logoColor=FB923C&label=crates.io&labelColor=1B120D&color=EA580C
[docs-badge]: https://img.shields.io/docsrs/ostiumcurl?style=flat-square&logo=docsdotrs&logoColor=FB923C&label=docs.rs&labelColor=1B120D&color=C2410C
[ci-badge]: https://img.shields.io/github/actions/workflow/status/tidesift/ostiumcurl/ci.yml?branch=main&style=flat-square&logo=githubactions&logoColor=FB923C&label=ci&labelColor=1B120D
[codecov-badge]: https://img.shields.io/codecov/c/github/tidesift/ostiumcurl?style=flat-square&logo=codecov&logoColor=F97316&label=coverage&labelColor=1B120D
[license-badge]: https://img.shields.io/badge/license-MIT%20%2F%20Apache--2.0-3F271B?style=flat-square&labelColor=1B120D

[github-url]: https://github.com/tidesift/ostiumcurl
[crates-url]: https://crates.io/crates/ostiumcurl
[docs-url]: https://docs.rs/ostiumcurl
[ci-url]: https://github.com/tidesift/ostiumcurl/actions/workflows/ci.yml
[codecov-url]: https://app.codecov.io/gh/tidesift/ostiumcurl
