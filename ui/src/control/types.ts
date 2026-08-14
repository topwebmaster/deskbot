export type Locale = "ru" | "en";
export type HealthState = "ready" | "degraded" | "disabled" | "unavailable";

export interface ComponentHealth {
  readonly state: HealthState;
  readonly detail: string;
}

export interface DeskbotStatus {
  readonly daemon: ComponentHealth;
  readonly extension: ComponentHealth;
  readonly accessibility: ComponentHealth;
  readonly session: ComponentHealth;
  readonly mcp: ComponentHealth;
  readonly platform: string;
  readonly focusedAllowedApp?: string;
  readonly snapshotNodeCount?: number;
}

export interface PermissionRule {
  readonly alias: string;
  readonly desktopId?: string;
  readonly executable?: string;
  readonly gtkApplicationId?: string;
  readonly wmClass?: string;
  readonly snap?: string;
  readonly flatpakId?: string;
  readonly launchDesktopId?: string;
  readonly read: boolean;
  readonly act: boolean;
  readonly launch: boolean;
}

export interface ConnectionInfo {
  readonly id: string;
  readonly kind: "mcp" | "control";
  readonly pid: number;
  readonly executable: string;
  readonly connectedAt: string;
  readonly reportedClient?: string;
}

export interface AuditEntry {
  readonly id: string;
  readonly timestamp: string;
  readonly level: "info" | "warning" | "error";
  readonly appAlias?: string;
  readonly operation: string;
  readonly outcome: string;
}

export interface EnablementResult {
  readonly state:
    | "enabled"
    | "already_enabled"
    | "requires_logout"
    | "requires_restart"
    | "manual_steps_required";
  readonly detail: string;
}

export interface InventoryConsentState {
  readonly enabled: boolean;
  readonly scope: "authorized_only" | "installed_inventory";
}

export interface InstalledApp {
  readonly desktopId: string;
  readonly name: string;
  readonly genericName?: string;
  readonly comment?: string;
  readonly executable?: string;
  readonly icon?: string;
  readonly packageType: "deb" | "snap" | "flatpak" | "appimage" | "wine" | "user" | "other" | string;
}

export interface ControlClient {
  status(): Promise<DeskbotStatus>;
  inventoryConsent(): Promise<InventoryConsentState>;
  setInventoryConsent(enabled: boolean): Promise<InventoryConsentState>;
  listPermissions(): Promise<readonly PermissionRule[]>;
  savePermissions(rules: readonly PermissionRule[]): Promise<void>;
  listConnections(): Promise<readonly ConnectionInfo[]>;
  listAudit(limit: number): Promise<readonly AuditEntry[]>;
  enableIntegration(): Promise<EnablementResult>;
  listInstalledApps(): Promise<readonly InstalledApp[]>;
}
