# GPUI Kit-only compatibility probe

This is a separate Cargo workspace on purpose. Its only dependency is GPUI Kit:
there is no direct GPUI dependency. Derives and actions! use the Kit facade.
Standalone GPUI's synchronous and async test attributes expand to absolute
`::gpui` paths, so the test build alone aliases Kit as `gpui`. Fast keeps
the facade-aware test attributes and needs no alias.

- 'cargo test --manifest-path tests/fixtures/kit-only/Cargo.toml' checks official GPUI.
- Add '--no-default-features --features fast' to check the GPUI Fast facade.
