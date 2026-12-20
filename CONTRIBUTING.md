# Contributing to Muuzika

Build on Windows x64 using the Rust MSVC toolchain and the Windows SDK as described in README.md. Run `cargo test --release --locked` and `cargo build --release --locked` before submitting changes.

For UI changes, check the player at all three heights and test the controls after moving the window. Use synthetic tracks and a mock server for tests. Keep personal files, credentials and local build output out of commits.
