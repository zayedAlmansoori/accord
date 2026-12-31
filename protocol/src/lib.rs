//! Agent communication primitives independent of providers and workflow decisions.
pub mod budget;
pub mod handshake;
#[cfg(target_os = "linux")]
pub mod linux;
pub mod objective;
pub mod packet;
pub mod receipt;
pub mod secure;

#[cfg(test)]
mod tests;
