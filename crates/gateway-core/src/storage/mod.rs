//! Pluggable storage/persistence backend abstraction.
//!
//! Provides a [`StorageBackend`] trait that allows swapping storage implementations
//! (SQLite, PostgreSQL, MySQL) via configuration. The [`StorageFactory`] creates
//! backends from config.

pub mod backend;
pub mod factory;
pub mod models;
pub mod sqlite;

#[cfg(feature = "storage-postgres")]
pub mod postgres;

#[cfg(feature = "storage-mysql")]
pub mod mysql;

pub use backend::{StorageBackend, StorageError, StoragePool};
pub use factory::StorageFactory;
pub use models::{ApiKey, Invitation, User};

#[cfg(test)]
mod models_tests;
