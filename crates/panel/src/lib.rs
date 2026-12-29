//! Control plane: the web API. It never runs as root; anything that needs root
//! is asked of the agent.

#![cfg_attr(test, allow(clippy::unwrap_used, clippy::panic))]

pub mod api;
pub mod crypto;
pub mod scheduler;
pub mod store;
