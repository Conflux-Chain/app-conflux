# CHANGELOG

## 2.3.0

1. Support persnal_sign and EIP712 sign.
2. Merge LedgerHQ 2.2.3: build with the built-in Rust triples, Rust SDK 1.48.3 and nightly-2026-09-15.
3. Return an error instead of exiting on malformed or oversized input, and accept messages over 4 KB.
4. Show amounts without the scientific notation, tell when a transaction has data that is not displayed, and refuse transactions with extra bytes.
5. Show the characters missing from the fonts, and backslashes, as escape sequences, and allow to sign binary messages, shown in hexadecimal.
6. Require the Blind Signing setting to sign EIP-712 messages.
