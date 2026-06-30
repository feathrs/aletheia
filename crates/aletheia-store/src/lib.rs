//! Persistence backends for trust records and behavioral correlations.

use aletheia_types::{ModerationEvent, ScopedId, UserRef};
use aletheia_trust::TrustSnapshot;
use async_trait::async_trait;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::Arc;
use thiserror::Error;
use tokio::sync::RwLock;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TrustRecord {
    pub user: ScopedId,
    pub context: ScopedId,
    pub strikes: u32,
    pub reputation: f64,
    #[serde(default)]
    pub notes: Vec<String>,
    pub updated_at_ms: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CorrelationKey {
    pub context: ScopedId,
    pub subject: ScopedId,
    pub kind: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CorrelationState {
    pub key: CorrelationKey,
    pub count: u64,
    pub window_start_ms: i64,
    pub last_seen_ms: i64,
    #[serde(default)]
    pub metadata: HashMap<String, String>,
}

#[derive(Debug, Error)]
pub enum StoreError {
    #[error("store operation failed: {0}")]
    Failed(String),
    #[error("record not found")]
    NotFound,
}

/// Durable or ephemeral storage of per-user trust within a context.
#[async_trait]
pub trait TrustStore: Send + Sync {
    async fn get_trust(
        &self,
        user: &ScopedId,
        context: &ScopedId,
    ) -> Result<TrustRecord, StoreError>;

    async fn put_trust(&self, record: TrustRecord) -> Result<(), StoreError>;

    async fn trust_snapshot(
        &self,
        user: &UserRef,
        context: &ScopedId,
    ) -> Result<TrustSnapshot, StoreError> {
        let record = self.get_trust(&user.identity, context).await?;
        Ok(TrustSnapshot {
            strikes: record.strikes,
            reputation: record.reputation,
            notes: record.notes,
        })
    }
}

/// Tracks rolling counts and cross-event correlations (join bursts, duplicate text, etc.).
#[async_trait]
pub trait CorrelationStore: Send + Sync {
    async fn get(&self, key: &CorrelationKey) -> Result<CorrelationState, StoreError>;

    async fn upsert(&self, state: CorrelationState) -> Result<(), StoreError>;

    async fn increment(
        &self,
        key: CorrelationKey,
        observed_at_ms: i64,
    ) -> Result<CorrelationState, StoreError> {
        let mut state = match self.get(&key).await {
            Ok(existing) => existing,
            Err(StoreError::NotFound) => CorrelationState {
                key: key.clone(),
                count: 0,
                window_start_ms: observed_at_ms,
                last_seen_ms: observed_at_ms,
                metadata: HashMap::new(),
            },
            Err(e) => return Err(e),
        };
        state.count += 1;
        state.last_seen_ms = observed_at_ms;
        self.upsert(state.clone()).await?;
        Ok(state)
    }

    async fn record_event(&self, event: &ModerationEvent) -> Result<(), StoreError>;
}

/// In-memory trust store for development and single-node sidecar deployment.
#[derive(Default)]
pub struct InMemoryTrustStore {
    inner: RwLock<HashMap<String, TrustRecord>>,
}

impl InMemoryTrustStore {
    pub fn new() -> Self {
        Self::default()
    }

    fn key(user: &ScopedId, context: &ScopedId) -> String {
        format!("{}|{}", user.canonical(), context.canonical())
    }
}

#[async_trait]
impl TrustStore for InMemoryTrustStore {
    async fn get_trust(
        &self,
        user: &ScopedId,
        context: &ScopedId,
    ) -> Result<TrustRecord, StoreError> {
        let guard = self.inner.read().await;
        guard
            .get(&Self::key(user, context))
            .cloned()
            .ok_or(StoreError::NotFound)
    }

    async fn put_trust(&self, record: TrustRecord) -> Result<(), StoreError> {
        let mut guard = self.inner.write().await;
        guard.insert(
            Self::key(&record.user, &record.context),
            record,
        );
        Ok(())
    }
}

/// In-memory correlation store.
#[derive(Default)]
pub struct InMemoryCorrelationStore {
    inner: RwLock<HashMap<String, CorrelationState>>,
}

impl InMemoryCorrelationStore {
    pub fn new() -> Self {
        Self::default()
    }

    fn key(key: &CorrelationKey) -> String {
        format!(
            "{}|{}|{}",
            key.context.canonical(),
            key.subject.canonical(),
            key.kind
        )
    }
}

#[async_trait]
impl CorrelationStore for InMemoryCorrelationStore {
    async fn get(&self, key: &CorrelationKey) -> Result<CorrelationState, StoreError> {
        let guard = self.inner.read().await;
        guard
            .get(&Self::key(key))
            .cloned()
            .ok_or(StoreError::NotFound)
    }

    async fn upsert(&self, state: CorrelationState) -> Result<(), StoreError> {
        let mut guard = self.inner.write().await;
        guard.insert(Self::key(&state.key), state);
        Ok(())
    }

    async fn record_event(&self, event: &ModerationEvent) -> Result<(), StoreError> {
        use aletheia_types::EventKind;

        if let EventKind::Presence(p) = &event.kind {
            let key = CorrelationKey {
                context: event.context.clone(),
                subject: p.user.identity.clone(),
                kind: format!("presence:{:?}", p.kind),
            };
            self.increment(key, event.observed_at_ms).await?;
        }
        Ok(())
    }
}

/// Bundles the persistence backends used by the moderation core.
pub struct StoreBundle {
    pub trust: Arc<dyn TrustStore>,
    pub correlation: Arc<dyn CorrelationStore>,
}

impl StoreBundle {
    pub fn in_memory() -> Self {
        Self {
            trust: Arc::new(InMemoryTrustStore::new()),
            correlation: Arc::new(InMemoryCorrelationStore::new()),
        }
    }
}
