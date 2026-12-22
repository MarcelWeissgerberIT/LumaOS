# Zunder trust anchors

[roots.bin](roots.bin) contains 14 unmodified RSA root certificates selected for the experimental [TLS client](../HTTPS.md). LumaOS does not read the user's host keychain. No keys, exceptions or additional authorities can be added by a website. Explicit server pins select a separate trust mode. These data are static and updates require a new launcher or source build.

## Source and redistribution

The source is the [Mozilla CA certificate data](https://raw.githubusercontent.com/mozilla-firefox/firefox/refs/heads/release/security/nss/lib/ckfw/builtins/certdata.txt) distributed in the [curl CA Extract](https://curl.se/docs/caextract.html), snapshot of 3 December 2026. This subset is distributed under the [Mozilla Public License 2.0](MPL-2.0.md). The only transformations are selection, PEM to DER decoding and binary framing. The bundle contains no curl or Mozilla executable code. The trust list is a project selection and does not implement all browser trust policies or future changes to the Mozilla store.

## Reproduce the table

1. Verify the SHA-256 of the source PEM bundle against `e356a5219f234da64b8589947e3a6f1ed9fc0906358c8d354d804bf3c0ff2f12`.
2. Decode each PEM certificate as DER and select the fingerprints below, in order.
3. Write the eight ASCII bytes `LUMA_CA1`, a zero timestamp and the count. Every integer is an unsigned little-endian 64-bit word. For each certificate write its unpadded byte length, the DER bytes and zero padding to an eight-byte boundary.
4. Verify the SHA-256 of the result against `e8752fda11488b3ae5fa964652526c784fc37b1df45a36be2b03ae60c5af8c92`. The launcher supplies the current Unix time in an ephemeral copy at boot.

| Certificate | SHA-256 of DER |
|---|---|
| ISRG Root X1 | `96bcec06264976f37460779acf28c5a7cfe8a3c0aae11a8ffcee05c0bddf08c6` |
| Amazon Root CA 1 | `8ecde6884f3d87b1125ba31ac3fcb13d7016de7f57cc904fe1cb97c6ae98196e` |
| Amazon Root CA 2 | `1ba5b2aa8c65401a82960118f80bec4f62304d83cec4713a19c39c011ea46db4` |
| DigiCert Global Root G2 | `cb3ccbb76031e5e0138f8dd39a23f9de47ffc35e43c1144cea27d46a5ab1cb5f` |
| DigiCert Trusted Root G4 | `552f7bdcf1a7af9e6ce672017f4f12abf77240c78e761ac203d1d9d20ac89988` |
| DigiCert TLS RSA4096 Root G5 | `371a00dc0533b3721a7eeb40e8419e70799d2b0a0f2c1d80693165f7cec4ad75` |
| GTS Root R1 | `d947432abde7b7fa90fc2e6b59101b1280e0e1c7e4e40fa3c6887fff57a7f4cf` |
| GlobalSign Root R46 | `4fa3126d8d3a11d1c4855a4f807cbad6cf919d3a5a88b03bea2c6372d93c40c9` |
| GlobalSign Root CA - R3 | `cbb522d7b7f127ad6a0113865bdf1cd4102e7d0759af635a7cf4720dc963c53b` |
| GlobalSign Root CA - R6 | `2cabeafe37d06ca22aba7391c0033d25982952c453647349763a3ab5ad6ccf69` |
| USERTrust RSA Certification Authority | `e793c9b02fd8aa13e21c31228accb08119643b749c898964b1746d46c3d4cbd2` |
| Sectigo Public Server Authentication Root R46 | `7bb647a62aeeac88bf257aa522d01ffea395e0ab45c73f93f65654ec38f25a06` |
| SSL.com TLS RSA Root CA 2022 | `8faf7d2e2cb4709bb8e0b33666bf75a5dd45b5de480f8ea8d4bfe6bebc17f2ed` |
| SSL.com Root Certification Authority RSA | `85666a562ee0be5ce925c1d8890a6f76a87ec16d4d7d5f29ea7419cf20123b69` |
