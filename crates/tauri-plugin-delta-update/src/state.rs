use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, RwLock};
use std::time::{Duration, Instant};

use delta_update_engine::{
    CheckOutcome, Engine, EngineError, EngineState, ErrorPayload, PreparedUpdate, StatePayload,
};
use tokio::sync::Mutex;

use crate::config::Config;

/// Map an engine failure to the observable state. The category string matches
/// the serde representation used on the wire.
pub fn failed_state(error: &EngineError) -> EngineState {
    let category = serde_json::to_value(error.category())
        .ok()
        .and_then(|value| value.as_str().map(str::to_owned))
        .unwrap_or_else(|| error.category().to_string());
    EngineState::Failed {
        category,
        error: error.to_payload(),
    }
}

/// Process-wide plugin state: engine handle, UI snapshot, PREPARED update and
/// the async command gate.
pub struct PluginState {
    engine: Option<Arc<Engine>>,
    /// Present when the engine could not be constructed. The host app still
    /// starts; update commands return this error instead of taking the window
    /// down with them.
    startup_error: Option<String>,
    current_version: String,
    snapshot: RwLock<EngineState>,
    target_version: RwLock<Option<String>>,
    /// Cached journal marker. Reading it on every payload build would hit the
    /// disk once per progress event; only skip/clear/startup can change it.
    skipped_version: RwLock<Option<String>>,
    /// From the last check: the oldest version the publisher still supports.
    min_supported_version: RwLock<Option<String>>,
    /// Last observed failure, kept after leaving `Failed` so a settings page
    /// can render "last check failed: ..." without the app hooking the event
    /// stream. Cleared on a successful check/prepare/health confirmation.
    last_error: RwLock<Option<ErrorPayload>>,
    last_check: RwLock<Option<(Instant, CheckOutcome)>>,
    prepared: RwLock<Option<PreparedUpdate>>,
    journal_root: PathBuf,
    auto_apply: bool,
    auto_confirm: bool,
    confirm_delay_ms: u64,
    /// A clean exit after this long discounts one unconfirmed start.
    exit_grace_period: Duration,
    started_at: Instant,
    auto_confirm_started: AtomicBool,
    awaiting_confirm: AtomicBool,
    gate: Mutex<()>,
}

impl PluginState {
    pub fn new(engine: Engine, config: &Config, journal_root: PathBuf) -> Self {
        let current_version = engine.config().current_version.clone();
        let skipped_version = engine.skipped_version();
        Self {
            engine: Some(Arc::new(engine)),
            startup_error: None,
            current_version,
            snapshot: RwLock::new(EngineState::Idle),
            target_version: RwLock::new(None),
            skipped_version: RwLock::new(skipped_version),
            min_supported_version: RwLock::new(None),
            last_error: RwLock::new(None),
            last_check: RwLock::new(None),
            prepared: RwLock::new(None),
            journal_root,
            auto_apply: config.auto_apply,
            auto_confirm: config.auto_confirm,
            confirm_delay_ms: config.confirm_delay_ms,
            exit_grace_period: Duration::from_secs(config.exit_grace_period_secs),
            started_at: Instant::now(),
            auto_confirm_started: AtomicBool::new(false),
            awaiting_confirm: AtomicBool::new(false),
            gate: Mutex::new(()),
        }
    }

    /// Build a state object without an engine. The application keeps running
    /// and every update command reports the configuration/startup error.
    pub fn disabled(error: &EngineError, config: &Config) -> Self {
        Self {
            engine: None,
            startup_error: Some(error.to_string()),
            current_version: String::new(),
            snapshot: RwLock::new(EngineState::Idle),
            target_version: RwLock::new(None),
            skipped_version: RwLock::new(None),
            min_supported_version: RwLock::new(None),
            last_error: RwLock::new(Some(error.to_payload())),
            last_check: RwLock::new(None),
            prepared: RwLock::new(None),
            journal_root: PathBuf::new(),
            auto_apply: false,
            auto_confirm: false,
            confirm_delay_ms: config.confirm_delay_ms,
            exit_grace_period: Duration::from_secs(config.exit_grace_period_secs),
            started_at: Instant::now(),
            auto_confirm_started: AtomicBool::new(false),
            awaiting_confirm: AtomicBool::new(false),
            gate: Mutex::new(()),
        }
    }

    pub fn engine(&self) -> Result<&Arc<Engine>, EngineError> {
        self.engine.as_ref().ok_or_else(|| {
            EngineError::ConfigInvalid(
                self.startup_error
                    .clone()
                    .unwrap_or_else(|| "update engine is not available".into()),
            )
        })
    }

    pub fn is_disabled(&self) -> bool {
        self.engine.is_none()
    }

    pub fn current_version(&self) -> &str {
        &self.current_version
    }

    pub fn snapshot(&self) -> EngineState {
        self.snapshot
            .read()
            .map(|state| state.clone())
            .unwrap_or(EngineState::Idle)
    }

    /// Record the new state.
    ///
    /// The transition table is an assertion, not a gate: an undocumented edge
    /// is logged and applied, because a bookkeeping bug must never freeze the
    /// UI. Progress ticks inside one state share its name and are not checked.
    pub fn set_state(&self, state: EngineState) {
        if let EngineState::Failed { error, .. } = &state {
            self.set_last_error(Some(error.clone()));
        }
        if let Ok(mut current) = self.snapshot.write() {
            if current.name() != state.name() && !current.can_transition_to(&state) {
                tracing::warn!(
                    from = current.name(),
                    to = state.name(),
                    "undocumented state transition; update docs/design/protocol.md and EngineState::can_transition_to"
                );
            }
            *current = state;
        }
    }

    pub fn last_error(&self) -> Option<ErrorPayload> {
        self.last_error.read().ok().and_then(|value| value.clone())
    }

    pub fn set_last_error(&self, error: Option<ErrorPayload>) {
        if let Ok(mut slot) = self.last_error.write() {
            *slot = error;
        }
    }

    /// Wire payload for a snapshot. Download/prepare/commit states carry the
    /// target version so the UI can label progress with "v2.1.0" instead of
    /// only a percentage; the engine states themselves stay version-agnostic.
    /// `target_version`/`skipped_version` are always attached so a window that
    /// opens later can render the offer without running a check first.
    pub fn payload(&self, snapshot: &EngineState) -> StatePayload {
        let mut payload = StatePayload::from_state(snapshot);
        if payload.version.is_none()
            && matches!(
                snapshot,
                EngineState::Downloading { .. }
                    | EngineState::Preparing { .. }
                    | EngineState::Committing { .. }
                    | EngineState::Failed { .. }
            )
        {
            payload.version = self.target_version();
        }
        payload.target_version = self.target_version();
        payload.skipped_version = self.skipped_version();
        payload.last_error = self.last_error();
        payload
    }

    pub fn target_version(&self) -> Option<String> {
        self.target_version
            .read()
            .ok()
            .and_then(|value| value.clone())
    }

    pub fn set_target_version(&self, version: Option<String>) {
        if let Ok(mut current) = self.target_version.write() {
            *current = version;
        }
    }

    pub fn skipped_version(&self) -> Option<String> {
        self.skipped_version
            .read()
            .ok()
            .and_then(|value| value.clone())
    }

    pub fn set_skipped_version(&self, version: Option<String>) {
        if let Ok(mut current) = self.skipped_version.write() {
            *current = version;
        }
    }

    pub fn min_supported_version(&self) -> Option<String> {
        self.min_supported_version
            .read()
            .ok()
            .and_then(|value| value.clone())
    }

    pub fn set_min_supported_version(&self, version: Option<String>) {
        if let Ok(mut current) = self.min_supported_version.write() {
            *current = version;
        }
    }

    pub fn record_check(&self, outcome: &CheckOutcome) {
        if let Ok(mut current) = self.last_check.write() {
            *current = Some((Instant::now(), outcome.clone()));
        }
    }

    /// The most recent successful check, if it is younger than `max_age`.
    /// `prepare` reuses it so a manual `check()` followed by `prepare()` does
    /// not fetch the manifest and signature twice.
    pub fn recent_check(&self, max_age: Duration) -> Option<CheckOutcome> {
        self.last_check
            .read()
            .ok()
            .and_then(|current| current.clone())
            .filter(|(at, _)| at.elapsed() <= max_age)
            .map(|(_, outcome)| outcome)
    }

    pub fn prepared(&self) -> Option<PreparedUpdate> {
        self.prepared.read().ok().and_then(|value| value.clone())
    }

    pub fn set_prepared(&self, prepared: Option<PreparedUpdate>) {
        if let Ok(mut current) = self.prepared.write() {
            *current = prepared;
        }
    }

    pub fn journal_root(&self) -> &PathBuf {
        &self.journal_root
    }

    pub fn auto_apply(&self) -> bool {
        self.auto_apply
    }

    pub fn auto_confirm(&self) -> bool {
        self.auto_confirm
    }

    pub fn confirm_delay_ms(&self) -> u64 {
        self.confirm_delay_ms
    }

    pub fn mark_auto_confirm_started(&self) -> bool {
        !self.auto_confirm_started.swap(true, Ordering::SeqCst)
    }

    /// A committed update is waiting for a health acknowledgement.
    pub fn mark_awaiting_confirm(&self, value: bool) {
        self.awaiting_confirm.store(value, Ordering::SeqCst);
    }

    pub fn awaiting_confirm(&self) -> bool {
        self.awaiting_confirm.load(Ordering::SeqCst)
    }

    /// Whether this session ran long enough for a clean exit to count as a
    /// normal use rather than an immediate crash.
    pub fn clean_exit_grace_elapsed(&self) -> bool {
        self.started_at.elapsed() >= self.exit_grace_period
    }

    pub fn gate(&self) -> &Mutex<()> {
        &self.gate
    }
}

#[cfg(test)]
mod tests {
    use delta_update_engine::{ErrorCategory, NetworkError};

    use super::*;

    #[test]
    fn failed_state_uses_the_wire_category() {
        let error = EngineError::Network(NetworkError::Timeout("slow".into()));
        match failed_state(&error) {
            EngineState::Failed { category, error } => {
                assert_eq!(category, "network");
                assert_eq!(error.code, "E_NETWORK_TIMEOUT");
                assert_eq!(error.category, ErrorCategory::Network);
                assert!(error.retryable);
            }
            other => panic!("unexpected state: {other:?}"),
        }
    }
}
