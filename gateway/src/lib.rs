//! Host process and external client adapters for Accord.
#[cfg(windows)]
mod job;
#[cfg(target_os = "linux")]
use accord_protocol::linux;
use accord_protocol::secure;
pub mod assurance;
pub mod transport;
