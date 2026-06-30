//! Generated protobuf types and conversions to [`aletheia_types`] domain values.

pub mod v1 {
    tonic::include_proto!("aletheia.v1");
}

pub use v1::moderation_service_client::ModerationServiceClient;
pub use v1::moderation_service_server::{ModerationService, ModerationServiceServer};
pub use v1::*;

use aletheia_types as domain;

pub fn scoped_id_to_proto(id: &domain::ScopedId) -> v1::ScopedId {
    v1::ScopedId {
        scope: id.scope.clone(),
        namespace: id.namespace.clone(),
        id: id.id.clone(),
    }
}

pub fn scoped_id_from_proto(id: &v1::ScopedId) -> domain::ScopedId {
    domain::ScopedId::new(id.scope.clone(), id.namespace.clone(), id.id.clone())
}

pub fn user_ref_to_proto(user: &domain::UserRef) -> v1::UserRef {
    v1::UserRef {
        identity: Some(scoped_id_to_proto(&user.identity)),
        attributes: user.attributes.clone(),
    }
}

pub fn user_ref_from_proto(user: &v1::UserRef) -> domain::UserRef {
    domain::UserRef {
        identity: user
            .identity
            .as_ref()
            .map(scoped_id_from_proto)
            .unwrap_or_else(|| domain::ScopedId::new("", "", "")),
        attributes: user.attributes.clone(),
    }
}

pub fn event_to_proto(event: &domain::ModerationEvent) -> v1::ModerationEvent {
    let kind = match &event.kind {
        domain::EventKind::Presence(p) => moderation_event::Kind::Presence(v1::PresenceEvent {
            user: Some(user_ref_to_proto(&p.user)),
            kind: presence_kind_to_proto(p.kind) as i32,
        }),
        domain::EventKind::Content(c) => moderation_event::Kind::Content(v1::ContentEvent {
            author: Some(user_ref_to_proto(&c.author)),
            body: c.body.clone(),
            kind: content_kind_to_proto(c.kind) as i32,
            metadata: c.metadata.clone(),
        }),
        domain::EventKind::NonContent(n) => moderation_event::Kind::NonContent(v1::NonContentEvent {
            actor: Some(user_ref_to_proto(&n.actor)),
            kind: non_content_kind_to_proto(n.kind) as i32,
            metadata: n.metadata.clone(),
        }),
    };

    v1::ModerationEvent {
        event_id: event.event_id.clone(),
        observed_at_ms: event.observed_at_ms,
        context: Some(scoped_id_to_proto(&event.context)),
        disposition: event.disposition.as_ref().map(disposition_to_proto),
        kind: Some(kind),
    }
}

pub fn event_from_proto(event: &v1::ModerationEvent) -> domain::ModerationEvent {
    let empty_user = || domain::UserRef::new(domain::ScopedId::new("", "", ""));

    let kind = match event.kind.as_ref() {
        Some(moderation_event::Kind::Presence(p)) => {
            domain::EventKind::Presence(domain::PresenceEvent {
                user: p.user.as_ref().map(user_ref_from_proto).unwrap_or_else(empty_user),
                kind: presence_kind_from_proto(p.kind),
            })
        }
        Some(moderation_event::Kind::Content(c)) => domain::EventKind::Content(domain::ContentEvent {
            author: c
                .author
                .as_ref()
                .map(user_ref_from_proto)
                .unwrap_or_else(empty_user),
            body: c.body.clone(),
            kind: content_kind_from_proto(c.kind),
            metadata: c.metadata.clone(),
        }),
        Some(moderation_event::Kind::NonContent(n)) => {
            domain::EventKind::NonContent(domain::NonContentEvent {
                actor: n
                    .actor
                    .as_ref()
                    .map(user_ref_from_proto)
                    .unwrap_or_else(empty_user),
                kind: non_content_kind_from_proto(n.kind),
                metadata: n.metadata.clone(),
            })
        }
        None => domain::EventKind::Presence(domain::PresenceEvent {
            user: empty_user(),
            kind: domain::PresenceKind::Unspecified,
        }),
    };

    domain::ModerationEvent {
        event_id: event.event_id.clone(),
        observed_at_ms: event.observed_at_ms,
        context: event
            .context
            .as_ref()
            .map(scoped_id_from_proto)
            .unwrap_or_else(|| domain::ScopedId::new("", "", "")),
        disposition: event.disposition.as_ref().map(disposition_from_proto),
        kind,
    }
}

pub fn verdict_to_proto(verdict: &domain::Verdict) -> v1::Verdict {
    let scores = &verdict.scores;
    v1::Verdict {
        event_id: verdict.event_id.clone(),
        action: verdict_action_to_proto(verdict.action) as i32,
        combined_score: verdict.combined_score.value(),
        scores: Some(v1::AssessmentScores {
            content_risk: scores.content.as_ref().map(|s| s.risk.value()).unwrap_or(0.0),
            trust_risk: scores.trust.as_ref().map(|s| s.risk.value()).unwrap_or(0.0),
            behavior_risk: scores
                .behavior
                .as_ref()
                .map(|s| s.risk.value())
                .unwrap_or(0.0),
            signals: scores.all_signals(),
        }),
        reasons: verdict.reasons.clone(),
        hints: Some(v1::VerdictHints {
            timeout_secs: verdict.hints.timeout_secs,
            message: verdict.hints.message.clone(),
            platform_actions: verdict.hints.platform_actions.clone(),
        }),
    }
}

pub fn verdict_from_proto(verdict: &v1::Verdict) -> domain::Verdict {
    let scores_proto = verdict.scores.as_ref();
    domain::Verdict {
        event_id: verdict.event_id.clone(),
        action: verdict_action_from_proto(verdict.action),
        combined_score: domain::RiskScore::clamped(verdict.combined_score),
        scores: domain::AssessmentScores {
            content: scores_proto.map(|s| domain::ContentScore {
                risk: domain::RiskScore::clamped(s.content_risk),
                signals: s.signals.clone(),
            }),
            trust: scores_proto.map(|s| domain::TrustScore {
                risk: domain::RiskScore::clamped(s.trust_risk),
                signals: vec![],
            }),
            behavior: scores_proto.map(|s| domain::BehaviorScore {
                risk: domain::RiskScore::clamped(s.behavior_risk),
                signals: vec![],
            }),
        },
        reasons: verdict.reasons.clone(),
        hints: verdict
            .hints
            .as_ref()
            .map(|h| domain::VerdictHints {
                timeout_secs: h.timeout_secs,
                message: h.message.clone(),
                platform_actions: h.platform_actions.clone(),
            })
            .unwrap_or_default(),
    }
}

fn disposition_to_proto(d: &domain::EventDisposition) -> v1::EventDisposition {
    v1::EventDisposition {
        visibility: visibility_to_proto(d.visibility) as i32,
        rules: Some(v1::RuleOverrides {
            disabled_rules: d.rules.disabled_rules.clone(),
            enabled_rules: d.rules.enabled_rules.clone(),
        }),
    }
}

fn disposition_from_proto(d: &v1::EventDisposition) -> domain::EventDisposition {
    domain::EventDisposition {
        visibility: visibility_from_proto(d.visibility),
        rules: d
            .rules
            .as_ref()
            .map(|r| domain::RuleOverrides {
                disabled_rules: r.disabled_rules.clone(),
                enabled_rules: r.enabled_rules.clone(),
            })
            .unwrap_or_default(),
    }
}

fn visibility_to_proto(v: domain::Visibility) -> v1::Visibility {
    match v {
        domain::Visibility::Unspecified => v1::Visibility::Unspecified,
        domain::Visibility::Public => v1::Visibility::Public,
        domain::Visibility::Moderators => v1::Visibility::Moderators,
        domain::Visibility::Private => v1::Visibility::Private,
        domain::Visibility::Internal => v1::Visibility::Internal,
    }
}

fn visibility_from_proto(v: i32) -> domain::Visibility {
    match v1::Visibility::try_from(v).unwrap_or(v1::Visibility::Unspecified) {
        v1::Visibility::Unspecified => domain::Visibility::Unspecified,
        v1::Visibility::Public => domain::Visibility::Public,
        v1::Visibility::Moderators => domain::Visibility::Moderators,
        v1::Visibility::Private => domain::Visibility::Private,
        v1::Visibility::Internal => domain::Visibility::Internal,
    }
}

fn presence_kind_to_proto(k: domain::PresenceKind) -> v1::PresenceKind {
    match k {
        domain::PresenceKind::Unspecified => v1::PresenceKind::Unspecified,
        domain::PresenceKind::Join => v1::PresenceKind::Join,
        domain::PresenceKind::Leave => v1::PresenceKind::Leave,
        domain::PresenceKind::Part => v1::PresenceKind::Part,
    }
}

fn presence_kind_from_proto(k: i32) -> domain::PresenceKind {
    match v1::PresenceKind::try_from(k).unwrap_or(v1::PresenceKind::Unspecified) {
        v1::PresenceKind::Unspecified => domain::PresenceKind::Unspecified,
        v1::PresenceKind::Join => domain::PresenceKind::Join,
        v1::PresenceKind::Leave => domain::PresenceKind::Leave,
        v1::PresenceKind::Part => domain::PresenceKind::Part,
    }
}

fn content_kind_to_proto(k: domain::ContentKind) -> v1::ContentKind {
    match k {
        domain::ContentKind::Unspecified => v1::ContentKind::Unspecified,
        domain::ContentKind::Message => v1::ContentKind::Message,
        domain::ContentKind::Command => v1::ContentKind::Command,
        domain::ContentKind::Edit => v1::ContentKind::Edit,
    }
}

fn content_kind_from_proto(k: i32) -> domain::ContentKind {
    match v1::ContentKind::try_from(k).unwrap_or(v1::ContentKind::Unspecified) {
        v1::ContentKind::Unspecified => domain::ContentKind::Unspecified,
        v1::ContentKind::Message => domain::ContentKind::Message,
        v1::ContentKind::Command => domain::ContentKind::Command,
        v1::ContentKind::Edit => domain::ContentKind::Edit,
    }
}

fn non_content_kind_to_proto(k: domain::NonContentKind) -> v1::NonContentKind {
    match k {
        domain::NonContentKind::Unspecified => v1::NonContentKind::Unspecified,
        domain::NonContentKind::Follow => v1::NonContentKind::Follow,
        domain::NonContentKind::Subscribe => v1::NonContentKind::Subscribe,
        domain::NonContentKind::Reaction => v1::NonContentKind::Reaction,
        domain::NonContentKind::Raid => v1::NonContentKind::Raid,
        domain::NonContentKind::ChannelPoints => v1::NonContentKind::ChannelPoints,
    }
}

fn non_content_kind_from_proto(k: i32) -> domain::NonContentKind {
    match v1::NonContentKind::try_from(k).unwrap_or(v1::NonContentKind::Unspecified) {
        v1::NonContentKind::Unspecified => domain::NonContentKind::Unspecified,
        v1::NonContentKind::Follow => domain::NonContentKind::Follow,
        v1::NonContentKind::Subscribe => domain::NonContentKind::Subscribe,
        v1::NonContentKind::Reaction => domain::NonContentKind::Reaction,
        v1::NonContentKind::Raid => domain::NonContentKind::Raid,
        v1::NonContentKind::ChannelPoints => domain::NonContentKind::ChannelPoints,
    }
}

fn verdict_action_to_proto(a: domain::VerdictAction) -> v1::VerdictAction {
    match a {
        domain::VerdictAction::Unspecified => v1::VerdictAction::Unspecified,
        domain::VerdictAction::Allow => v1::VerdictAction::Allow,
        domain::VerdictAction::Flag => v1::VerdictAction::Flag,
        domain::VerdictAction::Restrict => v1::VerdictAction::Restrict,
        domain::VerdictAction::Remove => v1::VerdictAction::Remove,
        domain::VerdictAction::Sanction => v1::VerdictAction::Sanction,
    }
}

fn verdict_action_from_proto(a: i32) -> domain::VerdictAction {
    match v1::VerdictAction::try_from(a).unwrap_or(v1::VerdictAction::Unspecified) {
        v1::VerdictAction::Unspecified => domain::VerdictAction::Unspecified,
        v1::VerdictAction::Allow => domain::VerdictAction::Allow,
        v1::VerdictAction::Flag => domain::VerdictAction::Flag,
        v1::VerdictAction::Restrict => domain::VerdictAction::Restrict,
        v1::VerdictAction::Remove => domain::VerdictAction::Remove,
        v1::VerdictAction::Sanction => domain::VerdictAction::Sanction,
    }
}
