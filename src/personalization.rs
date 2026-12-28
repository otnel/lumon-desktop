//! Opt-in personalization preferences and interaction events.
//!
//! Learning is disabled until the signed-in account explicitly opts in. Events
//! are account-scoped, deduplicated, kept for at most 90 days and can be
//! cleared or disabled by the account at any time.

use std::collections::HashSet;

use serde::{Deserialize, Serialize};

pub const RETENTION_DAYS: u64 = 90;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum InteractionKind {
    View,
    Search,
    Favorite,
    AddToCart,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InteractionEvent {
    pub account: String,
    pub request_id: String,
    pub product_id: String,
    pub kind: InteractionKind,
    pub occurred_at: u64,
}

#[derive(Default, Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct PersonalizationState {
    pub learning_enabled: bool,
    pub events: Vec<InteractionEvent>,
}

impl PersonalizationState {
    /// Enables learning only after explicit consent. Disabling also drops
    /// buffered events for the account.
    pub fn set_learning(&mut self, enabled: bool) {
        self.learning_enabled = enabled;
        if !enabled {
            self.events.clear();
        }
    }

    /// Records one event when learning is enabled. Duplicate `request_id`s and
    /// events older than the 90-day window are ignored; only the signed-in
    /// account's events are cleared together.
    pub fn record(&mut self, event: InteractionEvent, now: u64) -> bool {
        if !self.learning_enabled || event.account.is_empty() || event.request_id.is_empty() {
            return false;
        }
        let cutoff = now.saturating_sub(RETENTION_DAYS * 24 * 60 * 60);
        self.events.retain(|stored| stored.occurred_at >= cutoff);
        let seen: HashSet<(&str, &str)> = self
            .events
            .iter()
            .map(|stored| (stored.account.as_str(), stored.request_id.as_str()))
            .collect();
        if seen.contains(&(event.account.as_str(), event.request_id.as_str()))
            || event.occurred_at < cutoff
        {
            return false;
        }
        self.events.push(event);
        true
    }

    /// Deletes all learned events for one account (or all accounts when empty).
    pub fn clear(&mut self, account: Option<&str>) {
        match account {
            Some(account) => self.events.retain(|event| event.account != account),
            None => self.events.clear(),
        }
    }

    pub fn events_for<'a>(&'a self, account: &'a str) -> impl Iterator<Item = &'a InteractionEvent> {
        self.events.iter().filter(move |event| event.account == account)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn event(account: &str, request: &str, at: u64) -> InteractionEvent {
        InteractionEvent {
            account: account.into(),
            request_id: request.into(),
            product_id: "product-1".into(),
            kind: InteractionKind::View,
            occurred_at: at,
        }
    }

    #[test]
    fn learning_requires_explicit_opt_in_and_can_be_cleared() {
        let mut state = PersonalizationState::default();
        let now = 1_700_000_000;
        assert!(!state.record(event("a@example.test", "req-1", now), now));
        state.set_learning(true);
        assert!(state.record(event("a@example.test", "req-1", now), now));
        assert!(!state.record(event("a@example.test", "req-1", now), now), "deduplicated");
        assert!(state.record(event("a@example.test", "req-2", now + 1), now + 1));
        state.set_learning(false);
        assert!(state.events.is_empty());
    }

    #[test]
    fn events_are_isolated_by_account_and_expire_after_ninety_days() {
        let mut state = PersonalizationState::default();
        state.set_learning(true);
        let now = 1_700_000_000;
        assert!(state.record(event("a@example.test", "shared", now), now));
        assert!(state.record(event("b@example.test", "shared", now), now), "dedup is per account");
        state.clear(Some("a@example.test"));
        assert_eq!(state.events_for("a@example.test").count(), 0);
        assert_eq!(state.events_for("b@example.test").count(), 1);
        let later = now + (RETENTION_DAYS + 1) * 24 * 60 * 60;
        assert!(state.record(event("b@example.test", "req-old", later), later));
        assert!(state.events.iter().all(|event| event.request_id != "shared"));
    }
}
