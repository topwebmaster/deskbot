# Session-state gate

Version: 1.0.0. This document describes the Ubuntu 26.04 / GNOME 50 adapter;
portable core depends only on `SessionState` semantics.

The model plane is available only when a fresh observation confirms
`unlocked`. `locked`, `transitioning`, `unknown`, timeout, malformed D-Bus
data, provider loss, and disagreement all fail closed as `SESSION_LOCKED`.

## GNOME 50 evidence

The adapter reconciles two independent sources before every valid agent
request whose method starts with `deskbot_`:

1. Direct GNOME Shell ScreenShield at bus name
   `org.gnome.Shell.ScreenShield`, object `/org/gnome/ScreenSaver`, interface
   `org.gnome.ScreenSaver`, method `GetActive`.
2. The current user's primary graphical session selected exclusively through
   `org.freedesktop.login1.User.Display` on the system bus.

The logind session must belong to the daemon's effective UID and report
`Class=user`, `Type=wayland`, `Remote=false`, `Active=true`, `State=active`, a
non-empty seat, and `LockedHint=false`. The ScreenShield unique owner and
`User.Display` are read before and after the security-relevant properties; a
change makes the result `unknown`.

`XDG_SESSION_ID` is not trusted because it may be absent in a user service.
`GetSessionByPID(deskbotd)` is not used because a systemd user service can map
to the `Class=manager` session instead of the primary graphical session. The
proxy services `org.gnome.ScreenSaver` and `org.freedesktop.ScreenSaver` are not
security authorities.

## Lifecycle and limitations

A positive lock indication from either source closes the request immediately.
An unlocked result is never cached between requests. This v0.1 slice does not
yet maintain a continuous signal subscription or cancel an operation already
dispatched when the screen locks in the narrow interval after reconciliation.
No state-changing desktop operation may be declared production-ready until
continuous `ActiveChanged`, logind property/owner, sleep, and bus-loss handling
increments `session_epoch`, cancels work, clears accessibility caches, and
invalidates references. The currently implemented installed-application read
is bounded and performs no desktop action.

Unit tests cover lock evidence, source disagreement, owner/display replacement,
invalid UID/class/type/remote/active/state/seat values, and provider loss. Live
evidence must distinguish an unlocked observation from an actual lock-race
test; locking the developer's active session is not implicit in package
installation.
