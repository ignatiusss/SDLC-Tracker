//! Library root.
//!
//! Rust can keep the *logic* in a library crate (`lib.rs`) and only the
//! startup code in a binary (`main.rs`). That split is what lets the
//! integration tests in `tests/` import `sdlc_tracker_backend::...` —
//! tests cannot reach into a binary crate, so without this file the API
//! tests would have to duplicate everything.
//!
//! Rule of thumb used in this project: if a function could be tested or
//! reused, it belongs in the library; only process-startup code belongs in
//! `main.rs`.

pub mod db;
pub mod errors;
pub mod handlers;
pub mod models;
pub mod reports;
pub mod routes;
pub mod validate;
