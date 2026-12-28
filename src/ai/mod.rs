pub mod context_builder;
pub mod error;
pub mod failover;
pub mod groq;
pub mod habit_analyzer;
pub mod key_manager;
pub mod key_storage;
pub mod prompts;
pub mod provider;
pub mod response_parser;

pub use error::{AIError, FailureCategory};
pub use failover::{FailoverCompletion, FailoverManager};
pub use groq::GroqProvider;
pub use key_manager::{ApiKeyManager, GroqByokConfig, KeyHealthMetadata, KeyValidityStatus, RotationStrategy};
pub use key_storage::{KeySlot, KeyStorage, MemoryKeyStorage, NativeKeystoreStorage};
pub use provider::AIProvider;
