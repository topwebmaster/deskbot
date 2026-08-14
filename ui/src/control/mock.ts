import type {
  AuditEntry,
  ConnectionInfo,
  ControlClient,
  DeskbotStatus,
  EnablementResult,
  InventoryConsentState,
  PermissionRule,
} from "./types";

const initialRules: PermissionRule[] = [
  {
    alias: "calculator",
    desktopId: "org.gnome.Calculator.desktop",
    executable: "/usr/bin/gnome-calculator",
    read: true,
    act: true,
    launch: true,
  },
];

export class MockControlClient implements ControlClient {
  readonly #rules = [...initialRules];
  #inventoryConsent = false;

  async status(): Promise<DeskbotStatus> {
    return {
      daemon: { state: "ready", detail: "Mock control adapter" },
      extension: { state: "degraded", detail: "GNOME adapter is not connected in preview" },
      accessibility: { state: "disabled", detail: "Explicit consent is required" },
      session: { state: "ready", detail: "Unlocked preview session" },
      mcp: { state: "degraded", detail: "Preview client is not connected to MCP" },
      platform: "Preview / mock adapter",
    };
  }

  async listPermissions(): Promise<readonly PermissionRule[]> {
    return this.#rules;
  }

  async inventoryConsent(): Promise<InventoryConsentState> {
    return {
      enabled: this.#inventoryConsent,
      scope: this.#inventoryConsent ? "installed_inventory" : "authorized_only",
    };
  }

  async setInventoryConsent(enabled: boolean): Promise<InventoryConsentState> {
    this.#inventoryConsent = enabled;
    return this.inventoryConsent();
  }

  async savePermissions(rules: readonly PermissionRule[]): Promise<void> {
    this.#rules.splice(0, this.#rules.length, ...rules);
  }

  async listConnections(): Promise<readonly ConnectionInfo[]> {
    return [];
  }

  async listAudit(_limit: number): Promise<readonly AuditEntry[]> {
    return [];
  }

  async enableIntegration(): Promise<EnablementResult> {
    return {
      state: "manual_steps_required",
      detail: "Preview mode cannot change operating-system settings.",
    };
  }

  async listInstalledApps(): Promise<readonly import("./types").InstalledApp[]> {
    return [
      {
        desktopId: "org.gnome.Calculator.desktop",
        name: "Calculator",
        genericName: "Calculator",
        comment: "Perform arithmetic calculations",
        executable: "/usr/bin/gnome-calculator",
        packageType: "deb",
      },
      {
        desktopId: "firefox_firefox.desktop",
        name: "Firefox Web Browser",
        genericName: "Web Browser",
        comment: "Browse the Web",
        executable: "/snap/bin/firefox",
        packageType: "snap",
      },
      {
        desktopId: "org.videolan.VLC.desktop",
        name: "VLC Media Player",
        genericName: "Media Player",
        comment: "Read, capture and play streams",
        executable: "/usr/bin/flatpak",
        packageType: "flatpak",
      },
      {
        desktopId: "obsidian.desktop",
        name: "Obsidian",
        genericName: "Knowledge Base",
        comment: "Markdown notes and knowledge graph",
        executable: "/home/user/Applications/Obsidian.AppImage",
        packageType: "appimage",
      },
      {
        desktopId: "wine-notepad.desktop",
        name: "Notepad++ (Wine)",
        genericName: "Text Editor",
        comment: "Wine Windows Program",
        executable: "wine",
        packageType: "wine",
      },
    ];
  }
}
