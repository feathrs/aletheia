//! Platform-agnostic moderation domain model.
//!
//! Consumers (e.g. KumaBot) map native platform identifiers into [`ScopedId`] values
//! and attach optional [`UserRef::attributes`] that Aletheia treats as hints, not truth.

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use thiserror::Error;

/// A consumer-scoped identifier: `scope` (platform), `namespace` (room/guild), `id` (entity).
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct ScopedId {
    pub scope: String,
    pub namespace: String,
    pub id: String,
}

impl ScopedId {
    pub fn new(
        scope: impl Into<String>,
        namespace: impl Into<String>,
        id: impl Into<String>,
    ) -> Self {
        Self {
            scope: scope.into(),
            namespace: namespace.into(),
            id: id.into(),
        }
    }

    pub fn canonical(&self) -> String {
        format!("{}:{}:{}", self.scope, self.namespace, self.id)
    }
}

/// User identity as supplied by the consumer; attributes are opaque hints for scoring.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct UserRef {
    pub identity: ScopedId,
    #[serde(default)]
    pub attributes: HashMap<String, String>,
}

impl UserRef {
    pub fn new(identity: ScopedId) -> Self {
        Self {
            identity,
            attributes: HashMap::new(),
        }
    }

    pub fn with_attribute(mut self, key: impl Into<String>, value: impl Into<String>) -> Self {
        self.attributes.insert(key.into(), value.into());
        self
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Visibility {
    #[default]
    Unspecified,
    Public,
    Moderators,
    Private,
    Internal,
}

/// Per-event overrides and visibility hints from the submitting consumer.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct EventDisposition {
    pub visibility: Visibility,
    #[serde(default)]
    pub rules: RuleOverrides,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct RuleOverrides {
    #[serde(default)]
    pub disabled_rules: Vec<String>,
    #[serde(default)]
    pub enabled_rules: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ModerationEvent {
    pub event_id: String,
    pub observed_at_ms: i64,
    pub context: ScopedId,
    pub disposition: Option<EventDisposition>,
    pub kind: EventKind,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum EventKind {
    Presence(PresenceEvent),
    Content(ContentEvent),
    NonContent(NonContentEvent),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PresenceKind {
    Unspecified,
    Join,
    Leave,
    Part,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PresenceEvent {
    pub user: UserRef,
    pub kind: PresenceKind,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ContentKind {
    Unspecified,
    Message,
    Command,
    Edit,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ContentEvent {
    pub author: UserRef,
    pub body: String,
    pub kind: ContentKind,
    #[serde(default)]
    pub metadata: HashMap<String, String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NonContentKind {
    Unspecified,
    Follow,
    Subscribe,
    Reaction,
    Raid,
    ChannelPoints,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct NonContentEvent {
    pub actor: UserRef,
    pub kind: NonContentKind,
    #[serde(default)]
    pub metadata: HashMap<String, String>,
}

/// Normalized risk in `[0.0, 1.0]` where higher means more concerning.
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
pub struct RiskScore(pub f64);

impl RiskScore {
    pub const MIN: Self = Self(0.0);
    pub const MAX: Self = Self(1.0);

    pub fn clamped(value: f64) -> Self {
        Self(value.clamp(0.0, 1.0))
    }

    pub fn value(self) -> f64 {
        self.0
    }
}
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct ContentScore {
    pub risk: RiskScore,
    #[serde(default)]
    pub signals: Vec<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct TrustScore {
    pub risk: RiskScore,
    #[serde(default)]
    pub signals: Vec<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct BehaviorScore {
    pub risk: RiskScore,
    #[serde(default)]
    pub signals: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AssessmentScores {
    pub content: Option<ContentScore>,
    pub trust: Option<TrustScore>,
    pub behavior: Option<BehaviorScore>,
}

impl AssessmentScores {
    pub fn combined_risk(&self) -> RiskScore {
        let mut values = Vec::with_capacity(3);
        if let Some(s) = &self.content {
            values.push(s.risk.value());
        }
        if let Some(s) = &self.trust {
            values.push(s.risk.value());
        }
        if let Some(s) = &self.behavior {
            values.push(s.risk.value());
        }
        if values.is_empty() {
            return RiskScore::MIN;
        }
        // Weighted toward the highest contributing signal.
        let max = values.iter().copied().fold(0.0_f64, f64::max);
        let mean = values.iter().sum::<f64>() / values.len() as f64;
        RiskScore::clamped(max * 0.7 + mean * 0.3)
    }

    pub fn all_signals(&self) -> Vec<String> {
        let mut out = Vec::new();
        if let Some(s) = &self.content {
            out.extend(s.signals.iter().cloned());
        }
        if let Some(s) = &self.trust {
            out.extend(s.signals.iter().cloned());
        }
        if let Some(s) = &self.behavior {
            out.extend(s.signals.iter().cloned());
        }
        out
    }
}

/// Semantic moderation outcome; consumers map actions to platform-specific enforcement.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum VerdictAction {
    Unspecified,
    Allow,
    Flag,
    Restrict,
    Remove,
    Sanction,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct VerdictHints {
    pub timeout_secs: Option<u32>,
    pub message: Option<String>,
    #[serde(default)]
    pub platform_actions: HashMap<String, String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Verdict {
    pub event_id: String,
    pub action: VerdictAction,
    pub combined_score: RiskScore,
    pub scores: AssessmentScores,
    #[serde(default)]
    pub reasons: Vec<String>,
    pub hints: VerdictHints,
}

#[derive(Debug, Error)]
pub enum TypesError {
    #[error("invalid risk score {0}: must be in [0, 1]")]
    InvalidRisk(f64),
    #[error("missing required field: {0}")]
    MissingField(&'static str),
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn combined_risk_favors_elevated_signals() {
        let scores = AssessmentScores {
            content: Some(ContentScore {
                risk: RiskScore::clamped(0.2),
                signals: vec![],
            }),
            trust: Some(TrustScore {
                risk: RiskScore::clamped(0.9),
                signals: vec![],
            }),
            behavior: None,
        };
        assert!(scores.combined_risk().value() > 0.5);
    }
}
