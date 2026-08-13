//! Fail-closed GNOME and logind session lock observation.

use deskbot_protocol::SessionState;
use rustix::process::geteuid;
use std::{future::Future, pin::Pin, time::Duration};
use tokio::time::timeout;
use zbus::zvariant::OwnedObjectPath;

const SCREEN_SHIELD_BUS_NAME: &str = "org.gnome.Shell.ScreenShield";
const SCREEN_SHIELD_OBJECT_PATH: &str = "/org/gnome/ScreenSaver";
const SCREEN_SHIELD_INTERFACE: &str = "org.gnome.ScreenSaver";
const LOGIN_BUS_NAME: &str = "org.freedesktop.login1";
const LOGIN_USER_INTERFACE: &str = "org.freedesktop.login1.User";
const LOGIN_SESSION_INTERFACE: &str = "org.freedesktop.login1.Session";
const QUERY_TIMEOUT: Duration = Duration::from_millis(300);

/// Supplies a fresh, fail-closed session state for each model-plane request.
pub(crate) trait SessionObserver: Send + Sync {
    fn refresh_state(&self) -> Pin<Box<dyn Future<Output = SessionState> + Send + '_>>;
}

/// Direct GNOME `ScreenShield` observation corroborated by `systemd-logind`.
#[derive(Debug, Default)]
pub(crate) struct GnomeSessionObserver;

impl SessionObserver for GnomeSessionObserver {
    fn refresh_state(&self) -> Pin<Box<dyn Future<Output = SessionState> + Send + '_>> {
        Box::pin(async {
            match timeout(QUERY_TIMEOUT, query_observation()).await {
                Ok(Ok(observation)) => reconcile(&observation),
                Ok(Err(_)) | Err(_) => SessionState::Unknown,
            }
        })
    }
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
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
}
