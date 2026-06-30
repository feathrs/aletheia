//! In-memory store implementations for development and single-node deployment.
//!
//! A durable backend (e.g. SQLite) can live in a separate crate and be wired
//! through the same [`TrustStore`] / [`CorrelationStore`] traits.

use aletheia_core::{
    CorrelationKey, CorrelationState, CorrelationStore, EventKind, ModerationEvent, ScopedId,
    StoreError, TrustRecord, TrustStore,
};
use async_trait::async_trait;
use std::collections::HashMap;
use tokio::sync::RwLock;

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
        self.inner
            .read()
            .await
            .get(&Self::key(user, context))
            .cloned()
            .ok_or(StoreError::NotFound)
    }

    async fn put_trust(&self, record: TrustRecord) -> Result<(), StoreError> {
        self.inner
            .write()
            .await
            .insert(Self::key(&record.user, &record.context), record);
        Ok(())
    }
}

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
        self.inner
            .read()
            .await
            .get(&Self::key(key))
            .cloned()
            .ok_or(StoreError::NotFound)
    }

    async fn upsert(&self, state: CorrelationState) -> Result<(), StoreError> {
        self.inner
            .write()
            .await
            .insert(Self::key(&state.key), state);
        Ok(())
    }

    async fn record_event(&self, event: &ModerationEvent) -> Result<(), StoreError> {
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
