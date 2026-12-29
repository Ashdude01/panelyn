//! Root agent: accepts a fixed set of typed commands from one local user.

#![cfg_attr(test, allow(clippy::unwrap_used, clippy::panic))]

mod apps;
pub mod audit;
mod backup;
mod exec;
pub mod files;
pub mod os;
pub mod server;
mod site;
mod wordpress;
