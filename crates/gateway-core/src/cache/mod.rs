//! Pluggable cache backend abstraction.
//!
//! Provides a [`CacheBackend`] trait that allows swapping cache implementations
//! (in-memory, Redis, custom) via configuration. The [`CacheFactory`] creates
//! backends from config.

pub mod backend;
pub mod factory;
pub mod memory;

#[cfg(feature = "redis")]
pub mod redis;

pub use backend::{CacheBackend, CacheError, CacheInstanceConfig, CacheStats};
pub use factory::CacheFactory;
pub use memory::MemoryCache;
