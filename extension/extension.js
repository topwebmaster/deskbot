import Gio from 'gi://Gio';
import GLib from 'gi://GLib';
import Meta from 'gi://Meta';
import Shell from 'gi://Shell';

import {Extension} from 'resource:///org/gnome/shell/extensions/extension.js';
import * as Main from 'resource:///org/gnome/shell/ui/main.js';

const BUS_NAME = 'dev.deskbot.Shell';
const OBJECT_PATH = '/dev/deskbot/Shell';
const INTERFACE_XML = `
<node>
  <interface name="dev.deskbot.Shell1">
    <method name="GetSnapshot"><arg name="snapshot_json" type="s" direction="out"/></method>
    <method name="Activate">
      <arg name="window_id" type="s" direction="in"/>
      <arg name="focused" type="b" direction="out"/>
    </method>
    <method name="CaptureWindow">
      <arg name="window_id" type="s" direction="in"/>
      <arg name="image_png_base64" type="s" direction="out"/>
    </method>
    <signal name="WindowAdded"><arg name="window_json" type="s"/></signal>
    <signal name="WindowChanged"><arg name="window_json" type="s"/></signal>
    <signal name="WindowRemoved"><arg name="window_id" type="s"/></signal>
    <signal name="FocusChanged"><arg name="window_id" type="s"/></signal>
    <signal name="InventoryReset"><arg name="provider_epoch" type="s"/><arg name="revision" type="t"/></signal>
  </interface>
</node>`;

const SNAPSHOT_VERSION = 1;
const FOCUS_VERIFY_INTERVAL_MS = 25;
const FOCUS_VERIFY_TIMEOUT_MS = 1000;

function optionalString(value) {
    return typeof value === 'string' && value.length > 0 ? value : null;
}

function desktopId(app) {
    const id = optionalString(safeCall(() => app?.get_id()));
    // Shell.WindowTracker creates transient `window:<sequence>` applications
    // while it cannot associate a window with a desktop entry. That value is
    // a private Shell identity, not an XDG desktop ID, so publishing it as
    // desktop_id would turn an unknown field into false identity evidence.
    return id?.startsWith('window:') ? null : id;
}

function safeCall(callback, fallback = null) {
    try {
        return callback();
    } catch (_error) {
        return fallback;
    }
}

function windowKind(window) {
    switch (window.get_window_type()) {
    case Meta.WindowType.NORMAL:
        return 'normal';
    case Meta.WindowType.DIALOG:
        return 'dialog';
    case Meta.WindowType.MODAL_DIALOG:
        return 'modal_dialog';
    default:
        return 'other';
    }
}

function eligible(window) {
    const kind = windowKind(window);
    if (!['normal', 'dialog', 'modal_dialog'].includes(kind))
        return false;
    return !safeCall(() => window.is_skip_taskbar(), true);
}

function backend(window) {
    switch (safeCall(() => window.get_client_type())) {
    case Meta.WindowClientType.WAYLAND:
        return 'wayland';
    case Meta.WindowClientType.X11:
        return 'xwayland';
    default:
        return 'unknown';
    }
}

export default class DeskbotExtension extends Extension {
    enable() {
        this._epoch = GLib.uuid_string_random();
        this._revision = 0;
        this._windows = new Map();
        this._windowSignals = new Map();
        this._globalSignals = [];
        this._tracker = Shell.WindowTracker.get_default();

        this._dbus = Gio.DBusExportedObject.wrapJSObject(INTERFACE_XML, this);
        this._dbus.export(Gio.DBus.session, OBJECT_PATH);
        this._nameOwnerId = Gio.bus_own_name_on_connection(
            Gio.DBus.session,
            BUS_NAME,
            Gio.BusNameOwnerFlags.NONE,
            null,
            null
        );

        this._globalSignals.push([
            global.display,
            global.display.connect('window-created', (_display, window) => this._track(window, true)),
        ]);
        this._globalSignals.push([
            global.display,
            global.display.connect('notify::focus-window', () => this._focusChanged()),
        ]);

        for (const window of global.display.list_all_windows())
            this._track(window, false);

        this._emit('InventoryReset', new GLib.Variant('(st)', [this._epoch, this._revision]));
    }

    disable() {
        for (const [object, id] of this._globalSignals ?? [])
            object.disconnect(id);
        this._globalSignals = [];

        for (const window of [...(this._windows?.values() ?? [])])
            this._untrack(window, false);

        if (this._nameOwnerId) {
            Gio.bus_unown_name(this._nameOwnerId);
            this._nameOwnerId = 0;
        }
        this._dbus?.unexport();
        this._dbus = null;
        this._tracker = null;
        this._windows = null;
        this._windowSignals = null;
        this._epoch = null;
    }

    GetSnapshot() {
        const windows = [...this._windows.values()]
            .map(window => this._serializeWindow(window))
            .sort((left, right) => left.window_id.localeCompare(right.window_id));
        const focused = global.display.focus_window;
        const focusedId = focused && eligible(focused) ? this._windowId(focused) : null;
        return JSON.stringify({
            protocol_version: SNAPSHOT_VERSION,
            provider_epoch: this._epoch,
            revision: this._revision,
            focused_window_id: focusedId,
            windows,
        });
    }

    ActivateAsync([windowId], invocation) {
        const window = this._windows.get(windowId);
        if (!window || !eligible(window)) {
            invocation.return_dbus_error('dev.deskbot.Error.TargetUnavailable', 'target is unavailable');
            return;
        }

        if (window.minimized) {
            window.unminimize();
        }
        const ws = window.get_workspace();
        if (ws && ws !== global.workspace_manager.get_active_workspace()) {
            ws.activate(global.get_current_time());
        }
        window.activate(global.get_current_time());
        window.raise();
        Main.activateWindow(window);
        const started = GLib.get_monotonic_time();
        GLib.timeout_add(GLib.PRIORITY_DEFAULT, FOCUS_VERIFY_INTERVAL_MS, () => {
            if (global.display.focus_window === window) {
                invocation.return_value(new GLib.Variant('(b)', [true]));
                return GLib.SOURCE_REMOVE;
            }
            const elapsedMs = (GLib.get_monotonic_time() - started) / 1000;
            if (elapsedMs >= FOCUS_VERIFY_TIMEOUT_MS) {
                invocation.return_dbus_error('dev.deskbot.Error.FocusDenied', 'focus could not be verified');
                return GLib.SOURCE_REMOVE;
            }
            return GLib.SOURCE_CONTINUE;
        });
    }

    CaptureWindowAsync([windowId], invocation) {
        const window = this._windows.get(windowId);
        if (!window || !eligible(window)) {
            invocation.return_dbus_error('dev.deskbot.Error.TargetUnavailable', 'target is unavailable');
            return;
        }

        const rect = window.get_frame_rect();
        const screenshot = new Shell.Screenshot();
        const tempPath = GLib.build_filenamev([GLib.get_tmp_dir(), `deskbot-cap-${GLib.uuid_string_random()}.png`]);
        const file = Gio.File.new_for_path(tempPath);
        let stream;
        try {
            stream = file.replace(null, false, Gio.FileCreateFlags.NONE, null);
        } catch (error) {
            invocation.return_dbus_error('dev.deskbot.Error.CaptureFailed', String(error.message || error));
            return;
        }

        screenshot.screenshot_area(rect.x, rect.y, rect.width, rect.height, stream, (_obj, res) => {
            try {
                try { stream.close(null); } catch (_) {}
                const [success] = screenshot.screenshot_area_finish(res);
                if (!success) {
                    try { file.delete(null); } catch (_) {}
                    invocation.return_dbus_error('dev.deskbot.Error.CaptureFailed', 'screenshot area capture failed');
                    return;
                }
                const [ok, bytes] = file.load_contents(null);
                try { file.delete(null); } catch (_) {}
                if (!ok) {
                    invocation.return_dbus_error('dev.deskbot.Error.CaptureFailed', 'failed to read screenshot file');
                    return;
                }
                const base64 = GLib.base64_encode(bytes);
                invocation.return_value(new GLib.Variant('(s)', [base64]));
            } catch (error) {
                try { file.delete(null); } catch (_) {}
                invocation.return_dbus_error('dev.deskbot.Error.CaptureFailed', String(error.message || error));
            }
        });
    }

    _windowId(window) {
        return `${this._epoch}:${window.get_stable_sequence()}`;
    }

    _track(window, announce) {
        if (!eligible(window))
            return;
        const id = this._windowId(window);
        if (this._windows.has(id))
            return;

        this._windows.set(id, window);
        const changed = () => this._windowChanged(window);
        const signals = [
            window.connect('unmanaged', () => this._untrack(window, true)),
            window.connect('notify::title', changed),
            window.connect('notify::minimized', changed),
            window.connect('workspace-changed', changed),
        ];
        this._windowSignals.set(id, signals);

        this._revision++;
        if (announce)
            this._emit('WindowAdded', new GLib.Variant('(s)', [JSON.stringify(this._serializeWindow(window))]));
    }

    _untrack(window, announce) {
        const id = this._windowId(window);
        for (const signalId of this._windowSignals.get(id) ?? [])
            window.disconnect(signalId);
        this._windowSignals.delete(id);
        if (!this._windows.delete(id))
            return;
        this._revision++;
        if (announce)
            this._emit('WindowRemoved', new GLib.Variant('(s)', [id]));
    }

    _windowChanged(window) {
        const id = this._windowId(window);
        if (!this._windows.has(id))
            return;
        this._revision++;
        this._emit('WindowChanged', new GLib.Variant('(s)', [JSON.stringify(this._serializeWindow(window))]));
    }

    _focusChanged() {
        this._revision++;
        const focused = global.display.focus_window;
        const id = focused && eligible(focused) ? this._windowId(focused) : '';
        this._emit('FocusChanged', new GLib.Variant('(s)', [id]));
    }

    _emit(name, parameters) {
        this._dbus?.emit_signal(name, parameters);
    }

    _serializeWindow(window) {
        const app = safeCall(() => this._tracker.get_window_app(window));
        const workspace = safeCall(() => window.get_workspace()?.index());
        return {
            window_id: this._windowId(window),
            kind: windowKind(window),
            backend: backend(window),
            pid: safeCall(() => window.get_pid()),
            title: optionalString(safeCall(() => window.get_title())),
            workspace: Number.isInteger(workspace) ? workspace : null,
            minimized: Boolean(safeCall(() => window.minimized, false)),
            focused: global.display.focus_window === window,
            desktop_id: desktopId(app),
            gtk_application_id: optionalString(safeCall(() => window.get_gtk_application_id())),
            wm_class: optionalString(safeCall(() => window.get_wm_class())),
            sandboxed_app_id: optionalString(safeCall(() => window.get_sandboxed_app_id())),
            a11y_dbus_name: optionalString(safeCall(() => window.get_property('a11y-dbus-name'))),
            a11y_object_path: optionalString(safeCall(() => window.get_property('a11y-object-path'))),
        };
    }
}
