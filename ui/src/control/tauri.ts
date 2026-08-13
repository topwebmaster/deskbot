import { invoke } from "@tauri-apps/api/core";
import type {
  AuditEntry,
  ConnectionInfo,
  ControlClient,
  DeskbotStatus,
  EnablementResult,
  PermissionRule,
} from "./types";

export class TauriControlClient implements ControlClient {
  status(): Promise<DeskbotStatus> {
    return invoke("control_status");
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
}
