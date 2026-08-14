"""Static contract checks for the GNOME extension.

These tests deliberately do not claim that Mutter or a user D-Bus session was
exercised. Live GNOME verification is a separate release gate.
"""

import json
from pathlib import Path
import unittest
import xml.etree.ElementTree as ET


ROOT = Path(__file__).resolve().parents[2]
EXTENSION = ROOT / "extension"


class ExtensionContractTest(unittest.TestCase):
    def test_metadata_is_scoped_to_gnome_50_user_sessions(self) -> None:
        metadata = json.loads((EXTENSION / "metadata.json").read_text())
        self.assertEqual(metadata["uuid"], "deskbot@deskbot")
        self.assertEqual(metadata["shell-version"], ["50"])
        self.assertEqual(metadata["session-modes"], ["user"])

    def test_dbus_surface_is_exact_and_has_no_generic_eval(self) -> None:
        root = ET.parse(EXTENSION / "dev.deskbot.Shell1.xml").getroot()
        interface = root.find("./interface")
        self.assertIsNotNone(interface)
        self.assertEqual(interface.attrib["name"], "dev.deskbot.Shell1")
        methods = {node.attrib["name"] for node in interface.findall("method")}
        signals = {node.attrib["name"] for node in interface.findall("signal")}
        self.assertEqual(methods, {"GetSnapshot", "Activate", "CaptureWindow"})
        self.assertEqual(
            signals,
            {"WindowAdded", "WindowChanged", "WindowRemoved", "FocusChanged", "InventoryReset"},
        )

        source = (EXTENSION / "extension.js").read_text()
        self.assertNotIn("org.gnome.Shell.Eval", source)
        self.assertNotIn("global.get_pointer", source)
        self.assertNotIn("notify_keyval", source)

    def test_snapshot_contains_required_normalized_fields(self) -> None:
        source = (EXTENSION / "extension.js").read_text()
        for field in (
            "window_id",
            "kind",
            "backend",
            "pid",
            "title",
            "workspace",
            "minimized",
            "focused",
            "desktop_id",
            "gtk_application_id",
            "wm_class",
            "sandboxed_app_id",
            "a11y_dbus_name",
            "a11y_object_path",
        ):
            self.assertIn(f"{field}:", source)

    def test_transient_shell_application_id_is_not_desktop_identity(self) -> None:
        source = (EXTENSION / "extension.js").read_text()
        self.assertIn("id?.startsWith('window:') ? null : id", source)
        self.assertIn("desktop_id: desktopId(app)", source)

    def test_backend_comes_only_from_mutter_client_type(self) -> None:
        source = (EXTENSION / "extension.js").read_text()
        self.assertIn("window.get_client_type()", source)
        self.assertIn("Meta.WindowClientType.WAYLAND", source)
        self.assertIn("Meta.WindowClientType.X11", source)
        self.assertNotIn("GDK_BACKEND", source)
        self.assertNotIn("XDG_SESSION_TYPE", source)

    def test_accessibility_hints_are_exported_as_optional_evidence(self) -> None:
        source = (EXTENSION / "extension.js").read_text()
        self.assertIn("window.get_property('a11y-dbus-name')", source)
        self.assertIn("window.get_property('a11y-object-path')", source)
        self.assertIn("optionalString", source)


if __name__ == "__main__":
    unittest.main()
