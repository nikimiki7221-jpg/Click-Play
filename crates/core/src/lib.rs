//! UI-independent Click & Play launcher core.
pub mod auth;
pub mod config;
pub mod download;
pub mod java;
pub mod minecraft;
pub mod storage;

pub use anyhow::{Error, Result};
pub type Progress<'a> = &'a (dyn Fn(u64, u64, &str) + Send + Sync);
