//! Thin, validated IPC entry points. Commands delegate to services and return
//! `AppResult<T>`; they never expose raw filesystem paths or shell access.
//! Every command must be registered in `lib.rs` (`generate_handler!`) and
//! documented in docs/architecture/ipc-contracts.md.

pub mod app;
