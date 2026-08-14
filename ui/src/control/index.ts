import { MockControlClient } from "./mock";
import { TauriControlClient } from "./tauri";
import type {
  AuditEntry,
  ConnectionInfo,
  ControlClient,
  DeskbotStatus,
  EnablementResult,
  InventoryConsentState,
  PermissionRule,
} from "./types";

export function isTauriRuntime(): boolean {
  return (
    typeof window !== "undefined" &&
    ("__TAURI_INTERNALS__" in window || "isTauri" in window || "__TAURI__" in window)
  );
}

class DynamicControlClient implements ControlClient {
  private readonly tauri = new TauriControlClient();
  private readonly mock = new MockControlClient();

  private get client(): ControlClient {
    return isTauriRuntime() ? this.tauri : this.mock;
  }

  status(): Promise<DeskbotStatus> {
    return this.client.status();
  }

  inventoryConsent(): Promise<InventoryConsentState> {
    return this.client.inventoryConsent();
  }

  setInventoryConsent(enabled: boolean): Promise<InventoryConsentState> {
    return this.client.setInventoryConsent(enabled);
  }

  listPermissions(): Promise<readonly PermissionRule[]> {
    return this.client.listPermissions();
  }

  savePermissions(rules: readonly PermissionRule[]): Promise<void> {
    return this.client.savePermissions(rules);
  }

  listConnections(): Promise<readonly ConnectionInfo[]> {
    return this.client.listConnections();
  }

  listAudit(limit: number): Promise<readonly AuditEntry[]> {
    return this.client.listAudit(limit);
  }

  enableIntegration(): Promise<EnablementResult> {
    return this.client.enableIntegration();
  }

  listInstalledApps(): Promise<readonly import("./types").InstalledApp[]> {
    return this.client.listInstalledApps();
  }
}

export const controlClient: ControlClient = new DynamicControlClient();

export type * from "./types";

