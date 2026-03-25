# Contributing

## How to Contribute

1. Fork the repository.
2. Create a feature branch from `main`.
3. Make your changes, keeping commits focused and descriptive.
4. Follow all tests, lints, and formatting documentation.
5. Submit a pull request against `main` with a clear description of the change.

## Prerequisites

- Rust toolchain (stable)
- cargo

## Building

```sh
cargo build --workspace
cargo test --workspace
```

## Tests, Lints, & Formatting

Before submitting a PR, verify the following all pass:

```sh
cargo test --workspace
cargo clippy --workspace
cargo doc --workspace --no-deps
```

Address any warnings surfaced by `clippy` before opening the PR.

Then make sure the code is properly formatted:

```sh
cargo fmt --check
```

