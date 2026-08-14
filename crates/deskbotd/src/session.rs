//! Fail-closed GNOME and logind session lock observation.

use deskbot_protocol::SessionState;
use rustix::process::geteuid;
use std::{
    future::Future,
    pin::Pin,
    sync::{Arc, Mutex},
    time::Duration,
};
use tokio::time::timeout;
use zbus::zvariant::OwnedObjectPath;

const SCREEN_SHIELD_BUS_NAME: &str = "org.gnome.Shell.ScreenShield";
const SCREEN_SHIELD_OBJECT_PATH: &str = "/org/gnome/ScreenSaver";
const SCREEN_SHIELD_INTERFACE: &str = "org.gnome.ScreenSaver";
const LOGIN_BUS_NAME: &str = "org.freedesktop.login1";
const LOGIN_USER_INTERFACE: &str = "org.freedesktop.login1.User";
const LOGIN_SESSION_INTERFACE: &str = "org.freedesktop.login1.Session";
const QUERY_TIMEOUT: Duration = Duration::from_millis(300);
const WATCH_SCREEN_ACTIVE: u8 = 1 << 0;
const WATCH_SCREEN_OWNER: u8 = 1 << 1;
const WATCH_LOGIN_PROPERTIES: u8 = 1 << 2;
const WATCH_LOGIN_SLEEP: u8 = 1 << 3;
const WATCH_LOGIN_OWNER: u8 = 1 << 4;
const REQUIRED_WATCHERS: u8 = WATCH_SCREEN_ACTIVE
    | WATCH_SCREEN_OWNER
    | WATCH_LOGIN_PROPERTIES
    | WATCH_LOGIN_SLEEP
    | WATCH_LOGIN_OWNER;

/// Supplies a fresh, fail-closed session state for each model-plane request.
pub(crate) trait SessionObserver: Send + Sync {
    fn refresh_state(&self) -> Pin<Box<dyn Future<Output = SessionState> + Send + '_>>;
    fn session_epoch(&self) -> u64;
}

/// Direct GNOME `ScreenShield` observation corroborated by `systemd-logind`.
#[derive(Debug, Clone)]
pub(crate) struct GnomeSessionObserver {
    gate: Arc<SessionGate>,
}

impl GnomeSessionObserver {
    pub(crate) fn new() -> Self {
        let observer = Self {
            gate: Arc::new(SessionGate::requiring(REQUIRED_WATCHERS)),
        };
        start_continuous_watchers(observer.gate.clone());
        observer
    }

    /// Register a synchronous cancellation hook. Security events invoke the
    /// hook before their signal handler returns, so action dispatch does not
    /// depend on an async polling interval.
    pub(crate) fn on_invalidation(&self, hook: Arc<dyn Fn() + Send + Sync>) {
        self.gate.on_invalidation(hook);
    }
}

impl SessionObserver for GnomeSessionObserver {
    fn refresh_state(&self) -> Pin<Box<dyn Future<Output = SessionState> + Send + '_>> {
        Box::pin(async {
            let refresh = self.gate.begin_refresh();
            let observed = match timeout(QUERY_TIMEOUT, query_observation()).await {
                Ok(Ok(observation)) => reconcile(&observation),
                Ok(Err(_)) | Err(_) => SessionState::Unknown,
            };
            self.gate.commit_refresh(refresh, observed).state
        })
    }

    fn session_epoch(&self) -> u64 {
        self.gate.snapshot().session_epoch
    }
}

/// A fail-closed publication gate shared by request refreshes and continuous
/// D-Bus event listeners.
///
/// An event invalidates the last observation before any asynchronous
/// re-query. A refresh is accepted only if no event occurred after it began,
/// preventing a stale `Unlocked` result from reopening the model plane.
#[derive(Default)]
pub(crate) struct SessionGate {
    inner: Mutex<GateState>,
    invalidation_hooks: Mutex<Vec<Arc<dyn Fn() + Send + Sync>>>,
}

impl std::fmt::Debug for SessionGate {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("SessionGate")
            .field("snapshot", &self.snapshot())
            .finish_non_exhaustive()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct RefreshTicket {
    revision: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct GateSnapshot {
    pub(crate) state: SessionState,
    /// Monotonic invalidation generation. Orchestration must bind waits,
    /// snapshots and pre-dispatch leases to this value.
    pub(crate) session_epoch: u64,
}

#[derive(Debug, Clone, Copy)]
struct GateState {
    state: SessionState,
    revision: u64,
    session_epoch: u64,
    required_watchers: u8,
    active_watchers: u8,
}

impl Default for GateState {
    fn default() -> Self {
        Self {
            state: SessionState::Unknown,
            revision: 1,
            session_epoch: 1,
            required_watchers: 0,
            active_watchers: 0,
        }
    }
}

impl SessionGate {
    fn requiring(required_watchers: u8) -> Self {
        Self {
            inner: Mutex::new(GateState {
                required_watchers,
                ..GateState::default()
            }),
            invalidation_hooks: Mutex::new(Vec::new()),
        }
    }

    fn on_invalidation(&self, hook: Arc<dyn Fn() + Send + Sync>) {
        self.invalidation_hooks
            .lock()
            .expect("session invalidation hook mutex poisoned")
            .push(hook);
    }

    pub(crate) fn begin_refresh(&self) -> RefreshTicket {
        let inner = self.inner.lock().expect("session gate mutex poisoned");
        RefreshTicket {
            revision: inner.revision,
        }
    }

    pub(crate) fn commit_refresh(
        &self,
        ticket: RefreshTicket,
        observed: SessionState,
    ) -> GateSnapshot {
        let mut inner = self.inner.lock().expect("session gate mutex poisoned");
        if ticket.revision != inner.revision || inner.active_watchers != inner.required_watchers {
            // An event raced the query. Keep the event's fail-closed state and
            // require another complete two-source refresh.
            return inner.snapshot();
        }
        let mut invalidated = false;
        if observed != inner.state {
            inner.state = observed;
            // A transition into any non-unlocked state invalidates all work.
            // Unlock does not need a second bump: the preceding invalidation
            // already made old leases stale.
            if !observed.permits_model_plane() {
                inner.session_epoch = inner.session_epoch.saturating_add(1);
                invalidated = true;
            }
        }
        let snapshot = inner.snapshot();
        drop(inner);
        if invalidated {
            self.notify_invalidation();
        }
        snapshot
    }

    /// Fail closed immediately for owner loss/replacement, property changes,
    /// display-session changes, system-bus loss, or an undecodable signal.
    pub(crate) fn invalidate(&self) -> GateSnapshot {
        self.publish_event(SessionState::Unknown)
    }

    /// Positive ScreenShield/LockedHint evidence. A false/unlocked signal must
    /// call `invalidate`; it is not sufficient to reopen the model plane.
    pub(crate) fn observe_locked(&self) -> GateSnapshot {
        self.publish_event(SessionState::Locked)
    }

    /// Suspend/resume and logind PrepareForSleep are transitions, never proof
    /// of a usable unlocked graphical session.
    pub(crate) fn observe_transition(&self) -> GateSnapshot {
        self.publish_event(SessionState::Transitioning)
    }

    pub(crate) fn snapshot(&self) -> GateSnapshot {
        self.inner
            .lock()
            .expect("session gate mutex poisoned")
            .snapshot()
    }

    fn watcher_ready(&self, watcher: u8) {
        let mut inner = self.inner.lock().expect("session gate mutex poisoned");
        if inner.active_watchers & watcher == 0 {
            inner.active_watchers |= watcher;
            inner.revision = inner.revision.saturating_add(1);
            inner.state = SessionState::Unknown;
        }
    }

    fn watcher_failed(&self, watcher: u8) {
        let mut inner = self.inner.lock().expect("session gate mutex poisoned");
        inner.active_watchers &= !watcher;
        inner.revision = inner.revision.saturating_add(1);
        inner.session_epoch = inner.session_epoch.saturating_add(1);
        inner.state = SessionState::Unknown;
        drop(inner);
        self.notify_invalidation();
    }

    fn publish_event(&self, state: SessionState) -> GateSnapshot {
        let mut inner = self.inner.lock().expect("session gate mutex poisoned");
        inner.revision = inner.revision.saturating_add(1);
        inner.session_epoch = inner.session_epoch.saturating_add(1);
        inner.state = state;
        let snapshot = inner.snapshot();
        drop(inner);
        self.notify_invalidation();
        snapshot
    }

    fn notify_invalidation(&self) {
        let hooks = self
            .invalidation_hooks
            .lock()
            .expect("session invalidation hook mutex poisoned")
            .clone();
        for hook in hooks {
            hook();
        }
    }
}

impl GateState {
    fn snapshot(self) -> GateSnapshot {
        GateSnapshot {
            state: self.state,
            session_epoch: self.session_epoch,
        }
    }
}

#[derive(Debug, Clone, Copy)]
enum ListenerBus {
    Session,
    System,
}

#[derive(Debug, Clone, Copy)]
enum SignalEffect {
    ActiveChanged,
    PrepareForSleep,
    Invalidate,
}

fn start_continuous_watchers(gate: Arc<SessionGate>) {
    spawn_signal_watcher(
        "deskbot-screen-active",
        ListenerBus::Session,
        WATCH_SCREEN_ACTIVE,
        gate.clone(),
        SignalEffect::ActiveChanged,
        || {
            Ok(zbus::MatchRule::builder()
                .msg_type(zbus::message::Type::Signal)
                .sender(SCREEN_SHIELD_BUS_NAME)?
                .path(SCREEN_SHIELD_OBJECT_PATH)?
                .interface(SCREEN_SHIELD_INTERFACE)?
                .member("ActiveChanged")?
                .build())
        },
    );
    spawn_signal_watcher(
        "deskbot-screen-owner",
        ListenerBus::Session,
        WATCH_SCREEN_OWNER,
        gate.clone(),
        SignalEffect::Invalidate,
        || {
            Ok(zbus::MatchRule::builder()
                .msg_type(zbus::message::Type::Signal)
                .sender("org.freedesktop.DBus")?
                .interface("org.freedesktop.DBus")?
                .member("NameOwnerChanged")?
                .add_arg(SCREEN_SHIELD_BUS_NAME)?
                .build())
        },
    );
    // Listen broadly to login1 PropertiesChanged. This intentionally prefers
    // occasional conservative invalidation over missing a security-relevant
    // Display/session property change after the primary session switches.
    spawn_signal_watcher(
        "deskbot-login-properties",
        ListenerBus::System,
        WATCH_LOGIN_PROPERTIES,
        gate.clone(),
        SignalEffect::Invalidate,
        || {
            Ok(zbus::MatchRule::builder()
                .msg_type(zbus::message::Type::Signal)
                .sender(LOGIN_BUS_NAME)?
                .interface("org.freedesktop.DBus.Properties")?
                .member("PropertiesChanged")?
                .build())
        },
    );
    spawn_signal_watcher(
        "deskbot-login-sleep",
        ListenerBus::System,
        WATCH_LOGIN_SLEEP,
        gate.clone(),
        SignalEffect::PrepareForSleep,
        || {
            Ok(zbus::MatchRule::builder()
                .msg_type(zbus::message::Type::Signal)
                .sender(LOGIN_BUS_NAME)?
                .path("/org/freedesktop/login1")?
                .interface("org.freedesktop.login1.Manager")?
                .member("PrepareForSleep")?
                .build())
        },
    );
    spawn_signal_watcher(
        "deskbot-login-owner",
        ListenerBus::System,
        WATCH_LOGIN_OWNER,
        gate,
        SignalEffect::Invalidate,
        || {
            Ok(zbus::MatchRule::builder()
                .msg_type(zbus::message::Type::Signal)
                .sender("org.freedesktop.DBus")?
                .interface("org.freedesktop.DBus")?
                .member("NameOwnerChanged")?
                .add_arg(LOGIN_BUS_NAME)?
                .build())
        },
    );
}

fn spawn_signal_watcher<F>(
    name: &str,
    bus: ListenerBus,
    watcher: u8,
    gate: Arc<SessionGate>,
    effect: SignalEffect,
    build_rule: F,
) where
    F: Fn() -> zbus::Result<zbus::MatchRule<'static>> + Send + 'static,
{
    let thread_name = name.to_owned();
    let failed_gate = gate.clone();
    if std::thread::Builder::new()
        .name(thread_name)
        .spawn(move || {
            // Keep retrying after bus/service lifecycle changes. The watcher
            // bit is cleared before the backoff, so availability can recover
            // without ever leaving a stale `Unlocked` publication behind.
            loop {
                let result = run_signal_watcher(bus, watcher, &gate, effect, &build_rule);
                gate.watcher_failed(watcher);
                if result.is_ok() {
                    break;
                }
                std::thread::sleep(Duration::from_secs(1));
            }
        })
        .is_err()
    {
        failed_gate.watcher_failed(watcher);
    }
}

fn run_signal_watcher<F>(
    bus: ListenerBus,
    watcher: u8,
    gate: &SessionGate,
    effect: SignalEffect,
    build_rule: &F,
) -> zbus::Result<()>
where
    F: Fn() -> zbus::Result<zbus::MatchRule<'static>>,
{
    let connection = match bus {
        ListenerBus::Session => zbus::blocking::Connection::session()?,
        ListenerBus::System => zbus::blocking::Connection::system()?,
    };
    let rule = build_rule()?;
    let mut messages =
        zbus::blocking::MessageIterator::for_match_rule(rule, &connection, Some(16))?;
    gate.watcher_ready(watcher);

    for message in &mut messages {
        let message = message?;
        match effect {
            SignalEffect::ActiveChanged => {
                let (active,): (bool,) = message.body().deserialize()?;
                if active {
                    gate.observe_locked();
                } else {
                    gate.invalidate();
                }
            }
            SignalEffect::PrepareForSleep => {
                // Both entering and leaving sleep close the gate; only a new
                // full observation can prove the resumed session unlocked.
                let (_preparing,): (bool,) = message.body().deserialize()?;
                gate.observe_transition();
            }
            SignalEffect::Invalidate => {
                gate.invalidate();
            }
        }
    }
    Err(zbus::Error::Failure(
        "continuous session watcher ended".into(),
    ))
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct SessionProperties {
    uid: u32,
    class: String,
    kind: String,
    remote: bool,
    active: bool,
    state: String,
    locked_hint: bool,
    seat: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Observation {
    expected_uid: u32,
    screen_shield_owner_before: String,
    screen_shield_owner_after: String,
    screen_shield_active: bool,
    display_before: (String, OwnedObjectPath),
    display_after: (String, OwnedObjectPath),
    session: SessionProperties,
}

fn reconcile(observation: &Observation) -> SessionState {
    // Positive lock evidence always closes the model plane, even when the
    // independent source is concurrently becoming unavailable.
    if observation.screen_shield_active || observation.session.locked_hint {
        return SessionState::Locked;
    }

    let owner_stable = observation.screen_shield_owner_before.starts_with(':')
        && observation.screen_shield_owner_before == observation.screen_shield_owner_after;
    let display_stable = observation.display_before == observation.display_after
        && !observation.display_before.0.is_empty()
        && observation.display_before.1.as_str() != "/";
    let valid_graphical_session = observation.session.uid == observation.expected_uid
        && observation.session.class == "user"
        && observation.session.kind == "wayland"
        && !observation.session.remote
        && observation.session.active
        && observation.session.state == "active"
        && !observation.session.seat.is_empty();

    if owner_stable && display_stable && valid_graphical_session {
        SessionState::Unlocked
    } else {
        SessionState::Unknown
    }
}

async fn query_observation() -> zbus::Result<Observation> {
    let expected_uid = geteuid().as_raw();
    let session_bus = zbus::Connection::session().await?;
    let system_bus = zbus::Connection::system().await?;

    let owner_before = name_owner(&session_bus, SCREEN_SHIELD_BUS_NAME).await?;
    let display_before = display_session(&system_bus, expected_uid).await?;
    let screen_shield_active = screen_shield_active(&session_bus).await?;
    let session = session_properties(&system_bus, &display_before.1).await?;
    // Re-read both identities after all security-relevant properties. This
    // rejects owner replacement and display-session switching during a query.
    let display_after = display_session(&system_bus, expected_uid).await?;
    let owner_after = name_owner(&session_bus, SCREEN_SHIELD_BUS_NAME).await?;

    Ok(Observation {
        expected_uid,
        screen_shield_owner_before: owner_before,
        screen_shield_owner_after: owner_after,
        screen_shield_active,
        display_before,
        display_after,
        session,
    })
}

async fn name_owner(connection: &zbus::Connection, name: &str) -> zbus::Result<String> {
    let proxy = zbus::fdo::DBusProxy::new(connection).await?;
    Ok(proxy.get_name_owner(name.try_into()?).await?.to_string())
}

async fn screen_shield_active(connection: &zbus::Connection) -> zbus::Result<bool> {
    let proxy = zbus::Proxy::new(
        connection,
        SCREEN_SHIELD_BUS_NAME,
        SCREEN_SHIELD_OBJECT_PATH,
        SCREEN_SHIELD_INTERFACE,
    )
    .await?;
    proxy.call("GetActive", &()).await
}

async fn display_session(
    connection: &zbus::Connection,
    uid: u32,
) -> zbus::Result<(String, OwnedObjectPath)> {
    let user_path = format!("/org/freedesktop/login1/user/_{uid}");
    let proxy =
        zbus::Proxy::new(connection, LOGIN_BUS_NAME, user_path, LOGIN_USER_INTERFACE).await?;
    let actual_uid: u32 = proxy.get_property("UID").await?;
    if actual_uid != uid {
        return Err(zbus::Error::Failure("logind user UID mismatch".into()));
    }
    proxy.get_property("Display").await
}

async fn session_properties(
    connection: &zbus::Connection,
    path: &OwnedObjectPath,
) -> zbus::Result<SessionProperties> {
    let proxy = zbus::Proxy::new(
        connection,
        LOGIN_BUS_NAME,
        path.as_str(),
        LOGIN_SESSION_INTERFACE,
    )
    .await?;
    let (uid, _user_path): (u32, OwnedObjectPath) = proxy.get_property("User").await?;
    let (seat, _seat_path): (String, OwnedObjectPath) = proxy.get_property("Seat").await?;
    Ok(SessionProperties {
        uid,
        class: proxy.get_property("Class").await?,
        kind: proxy.get_property("Type").await?,
        remote: proxy.get_property("Remote").await?,
        active: proxy.get_property("Active").await?,
        state: proxy.get_property("State").await?,
        locked_hint: proxy.get_property("LockedHint").await?,
        seat,
    })
}

#[cfg(test)]
pub(crate) mod test_support {
    use super::*;
    use std::{collections::VecDeque, sync::Mutex};

    pub(crate) struct SequenceObserver {
        states: Mutex<VecDeque<SessionState>>,
    }

    impl SequenceObserver {
        pub(crate) fn new(states: impl IntoIterator<Item = SessionState>) -> Self {
            Self {
                states: Mutex::new(states.into_iter().collect()),
            }
        }
    }

    impl SessionObserver for SequenceObserver {
        fn refresh_state(&self) -> Pin<Box<dyn Future<Output = SessionState> + Send + '_>> {
            let state = self
                .states
                .lock()
                .expect("mock session observer mutex poisoned")
                .pop_front()
                .unwrap_or(SessionState::Unknown);
            Box::pin(async move { state })
        }

        fn session_epoch(&self) -> u64 {
            1
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    fn observation() -> Observation {
        let display = (
            "2".into(),
            OwnedObjectPath::try_from("/org/freedesktop/login1/session/_32").unwrap(),
        );
        Observation {
            expected_uid: 1000,
            screen_shield_owner_before: ":1.42".into(),
            screen_shield_owner_after: ":1.42".into(),
            screen_shield_active: false,
            display_before: display.clone(),
            display_after: display,
            session: SessionProperties {
                uid: 1000,
                class: "user".into(),
                kind: "wayland".into(),
                remote: false,
                active: true,
                state: "active".into(),
                locked_hint: false,
                seat: "seat0".into(),
            },
        }
    }

    #[test]
    fn two_confirmed_sources_allow_unlocked() {
        assert_eq!(reconcile(&observation()), SessionState::Unlocked);
    }

    #[test]
    fn positive_lock_evidence_wins_source_disagreement() {
        let mut screen = observation();
        screen.screen_shield_active = true;
        assert_eq!(reconcile(&screen), SessionState::Locked);

        let mut logind = observation();
        logind.session.locked_hint = true;
        assert_eq!(reconcile(&logind), SessionState::Locked);
    }

    #[test]
    fn owner_or_display_change_is_unknown() {
        let mut owner = observation();
        owner.screen_shield_owner_after = ":1.43".into();
        assert_eq!(reconcile(&owner), SessionState::Unknown);

        let mut display = observation();
        display.display_after.0 = "3".into();
        assert_eq!(reconcile(&display), SessionState::Unknown);
    }

    #[test]
    fn invalid_graphical_session_properties_are_unknown() {
        let mutations: &[fn(&mut Observation)] = &[
            |o| o.session.uid = 1001,
            |o| o.session.class = "manager".into(),
            |o| o.session.kind = "x11".into(),
            |o| o.session.remote = true,
            |o| o.session.active = false,
            |o| o.session.state = "online".into(),
            |o| o.session.seat.clear(),
        ];
        for mutate in mutations {
            let mut invalid = observation();
            mutate(&mut invalid);
            assert_eq!(reconcile(&invalid), SessionState::Unknown);
        }
    }

    #[test]
    fn asynchronous_event_prevents_stale_unlock_publication() {
        let gate = SessionGate::default();
        let ticket = gate.begin_refresh();
        let invalidated = gate.invalidate();
        let after_late_refresh = gate.commit_refresh(ticket, SessionState::Unlocked);

        assert_eq!(invalidated.state, SessionState::Unknown);
        assert_eq!(after_late_refresh, invalidated);
    }

    #[test]
    fn unlock_signal_alone_never_reopens_gate() {
        let gate = SessionGate::default();
        let first = gate.observe_locked();
        // ActiveChanged(false) and LockedHint(false) are merely invitations to
        // refresh both sources; listeners must invalidate rather than publish
        // Unlocked directly.
        let pending_refresh = gate.invalidate();

        assert_eq!(first.state, SessionState::Locked);
        assert_eq!(pending_refresh.state, SessionState::Unknown);
        assert!(pending_refresh.session_epoch > first.session_epoch);

        let ticket = gate.begin_refresh();
        let reopened = gate.commit_refresh(ticket, SessionState::Unlocked);
        assert_eq!(reopened.state, SessionState::Unlocked);
    }

    #[test]
    fn every_security_event_invalidates_captured_epoch() {
        let gate = SessionGate::default();
        let ticket = gate.begin_refresh();
        let unlocked = gate.commit_refresh(ticket, SessionState::Unlocked);

        let locked = gate.observe_locked();
        let transitioning = gate.observe_transition();
        let unavailable = gate.invalidate();

        assert!(locked.session_epoch > unlocked.session_epoch);
        assert!(transitioning.session_epoch > locked.session_epoch);
        assert!(unavailable.session_epoch > transitioning.session_epoch);
        assert!(!locked.state.permits_model_plane());
        assert!(!transitioning.state.permits_model_plane());
        assert!(!unavailable.state.permits_model_plane());
    }

    #[test]
    fn repeated_events_are_not_coalesced_into_a_valid_lease() {
        let gate = SessionGate::default();
        let first = gate.invalidate();
        let second = gate.invalidate();
        assert!(second.session_epoch > first.session_epoch);
    }

    #[test]
    fn invalidation_hook_runs_synchronously_with_security_event() {
        let gate = SessionGate::default();
        let calls = Arc::new(AtomicUsize::new(0));
        let observed = calls.clone();
        gate.on_invalidation(Arc::new(move || {
            observed.fetch_add(1, Ordering::SeqCst);
        }));

        gate.observe_locked();
        assert_eq!(calls.load(Ordering::SeqCst), 1);
        gate.observe_transition();
        assert_eq!(calls.load(Ordering::SeqCst), 2);
    }

    #[test]
    fn missing_or_failed_required_watcher_keeps_gate_closed() {
        let gate = SessionGate::requiring(WATCH_SCREEN_ACTIVE | WATCH_LOGIN_PROPERTIES);
        gate.watcher_ready(WATCH_SCREEN_ACTIVE);
        let ticket = gate.begin_refresh();
        assert_eq!(
            gate.commit_refresh(ticket, SessionState::Unlocked).state,
            SessionState::Unknown
        );

        gate.watcher_ready(WATCH_LOGIN_PROPERTIES);
        let ticket = gate.begin_refresh();
        assert_eq!(
            gate.commit_refresh(ticket, SessionState::Unlocked).state,
            SessionState::Unlocked
        );

        gate.watcher_failed(WATCH_SCREEN_ACTIVE);
        assert_eq!(gate.snapshot().state, SessionState::Unknown);
        let ticket = gate.begin_refresh();
        assert_eq!(
            gate.commit_refresh(ticket, SessionState::Unlocked).state,
            SessionState::Unknown
        );
    }

    #[tokio::test]
    #[ignore = "requires a live unlocked GNOME Wayland session and systemd-logind"]
    async fn live_required_watchers_and_two_source_refresh_reach_unlocked() {
        let observer = GnomeSessionObserver::new();
        for _ in 0..30 {
            if observer.refresh_state().await == SessionState::Unlocked {
                return;
            }
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
        panic!("live session gate did not establish all watchers and confirm unlocked");
    }
}
