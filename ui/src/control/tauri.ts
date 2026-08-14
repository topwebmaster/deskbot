import { invoke } from "@tauri-apps/api/core";
import type {
  AuditEntry,
  ConnectionInfo,
  ControlClient,
  DeskbotStatus,
  EnablementResult,
  InventoryConsentState,
  PermissionRule,
} from "./types";

export class TauriControlClient implements ControlClient {
  status(): Promise<DeskbotStatus> {
    return invoke("control_status");
  }

  inventoryConsent(): Promise<InventoryConsentState> {
    return invoke("control_get_inventory_consent");
  }

  setInventoryConsent(enabled: boolean): Promise<InventoryConsentState> {
    return invoke("control_set_inventory_consent", { enabled });
  }

  listPermissions(): Promise<readonly PermissionRule[]> {
    return invoke("control_list_permissions");
  }

  savePermissions(rules: readonly PermissionRule[]): Promise<void> {
    return invoke("control_save_permissions", { rules });
  }

  listConnections(): Promise<readonly ConnectionInfo[]> {
    return invoke("control_list_connections");
  }

  listAudit(limit: number): Promise<readonly AuditEntry[]> {
    return invoke("control_list_audit", { limit });
  }

  enableIntegration(): Promise<EnablementResult> {
    return invoke("control_enable_integration");
  }

  async listInstalledApps(): Promise<readonly import("./types").InstalledApp[]> {
    type RawApp = {
      desktop_id: string;
      name: string;
      generic_name?: string;
      comment?: string;
      executable?: string;
      icon?: string;
      package_type: string;
    };
    const rawList = await invoke<RawApp[]>("control_list_installed_applications");
    return rawList.map((app) => ({
      desktopId: app.desktop_id,
      name: app.name,
      genericName: app.generic_name,
      comment: app.comment,
      executable: app.executable,
      icon: app.icon,
      packageType: app.package_type as import("./types").InstalledApp["packageType"],
    }));
  }
}
