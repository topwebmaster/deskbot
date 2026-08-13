import type {
  AuditEntry,
  ConnectionInfo,
  ControlClient,
  DeskbotStatus,
  EnablementResult,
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
}
