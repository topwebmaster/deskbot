import { useEffect, useMemo, useState } from "react";
import type { ControlClient, InstalledApp, InventoryConsentState, PermissionRule } from "../control";
import type { TranslationKey } from "../i18n";
import { ErrorState, ScreenHeader } from "./shared";

export function PermissionsScreen({ client, t }: { client: ControlClient; t: (key: TranslationKey) => string }) {
  const [rules, setRules] = useState<readonly PermissionRule[]>([]);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string>();
  const [saved, setSaved] = useState(false);
  const [alias, setAlias] = useState("");
  const [desktopId, setDesktopId] = useState("");
  const [executable, setExecutable] = useState("");
  const [inventoryConsent, setInventoryConsent] = useState<InventoryConsentState>();
  const [inventoryError, setInventoryError] = useState<string>();
  const [inventoryLoading, setInventoryLoading] = useState(true);
  const [inventorySaving, setInventorySaving] = useState(false);

  const [installedApps, setInstalledApps] = useState<readonly InstalledApp[]>([]);
  const [appsLoading, setAppsLoading] = useState(true);
  const [searchQuery, setSearchQuery] = useState("");
  const [activeFilter, setActiveFilter] = useState<string>("all");

  useEffect(() => {
    setError(undefined);
    setLoading(true);
    void client.listPermissions()
      .then(setRules)
      .catch((cause: unknown) => setError(String(cause)))
      .finally(() => setLoading(false));
  }, [client]);

  useEffect(() => {
    setInventoryError(undefined);
    setInventoryLoading(true);
    void client.inventoryConsent()
      .then(setInventoryConsent)
      .catch((cause: unknown) => setInventoryError(String(cause)))
      .finally(() => setInventoryLoading(false));
  }, [client]);

  useEffect(() => {
    setAppsLoading(true);
    void client.listInstalledApps()
      .then(setInstalledApps)
      .catch(() => setInstalledApps([]))
      .finally(() => setAppsLoading(false));
  }, [client]);

  const updateInventoryConsent = async () => {
    if (!inventoryConsent || inventorySaving) return;
    setInventoryError(undefined);
    setInventorySaving(true);
    try {
      const confirmed = await client.setInventoryConsent(!inventoryConsent.enabled);
      setInventoryConsent(confirmed);
    } catch (cause) {
      setInventoryError(String(cause));
    } finally {
      setInventorySaving(false);
    }
  };

  const toggle = (index: number, field: "read" | "act" | "launch") => {
    setSaved(false);
    setRules((current) => current.map((rule, item) => {
      if (item !== index) return rule;
      if (field === "act" && !rule.act) return { ...rule, read: true, act: true };
      if (field === "read" && rule.read) return { ...rule, read: false, act: false };
      if (field === "launch" && !rule.launch) {
        return {
          ...rule,
          launch: true,
          launchDesktopId: rule.launchDesktopId || rule.desktopId,
        };
      }
      return { ...rule, [field]: !rule[field] };
    }));
  };

  const addRule = () => {
    const cleanAlias = alias
      .toLowerCase()
      .replace(/[^a-z0-9_-]/g, "-")
      .replace(/^[^a-z0-9]+|[^a-z0-9]+$/g, "")
      .slice(0, 64);
    const cleanExec = executable.trim();
    if (!cleanAlias || !cleanExec || rules.some((rule) => rule.alias === cleanAlias)) return;
    const cleanDesktopId = desktopId.trim() || undefined;
    setRules((current) => [...current, {
      alias: cleanAlias,
      desktopId: cleanDesktopId,
      executable: cleanExec,
      read: true,
      act: false,
      launch: Boolean(cleanDesktopId),
      launchDesktopId: cleanDesktopId,
    }]);
    setAlias("");
    setDesktopId("");
    setExecutable("");
    setSaved(false);
  };

  const addAppToRules = (app: InstalledApp) => {
    const rawAlias = (app.desktopId.replace(/\.desktop$/i, "").split(".").pop() || app.name)
      .toLowerCase()
      .replace(/[^a-z0-9_-]/g, "-")
      .replace(/^[^a-z0-9]+|[^a-z0-9]+$/g, "")
      .slice(0, 64) || "app";

    let uniqueAlias = rawAlias;
    let counter = 1;
    while (rules.some((r) => r.alias === uniqueAlias)) {
      uniqueAlias = `${rawAlias.slice(0, 58)}_${counter++}`;
    }

    const isSnap = app.packageType === "snap";
    const isFlatpak = app.packageType === "flatpak";
    const snapId = isSnap ? (app.desktopId.replace(/\.desktop$/i, "") || uniqueAlias) : undefined;
    const flatpakId = isFlatpak ? (app.desktopId.replace(/\.desktop$/i, "") || undefined) : undefined;
    const exec = (isSnap || isFlatpak)
      ? undefined
      : (app.executable || (app.packageType === "wine" ? "wine" : `/usr/bin/${uniqueAlias}`));

    setRules((current) => [
      ...current,
      {
        alias: uniqueAlias,
        desktopId: app.desktopId,
        executable: exec,
        snap: snapId,
        flatpakId: flatpakId,
        read: true,
        act: false,
        launch: true,
        launchDesktopId: app.desktopId,
      },
    ]);
    setSaved(false);
  };

  const removeRule = (index: number) => {
    setRules((current) => current.filter((_rule, item) => item !== index));
    setSaved(false);
  };

  const save = async () => {
    setError(undefined);
    setSaved(false);
    try {
      await client.savePermissions(rules);
      setSaved(true);
    } catch (cause) {
      setError(String(cause));
    }
  };

  const filteredApps = useMemo(() => {
    const query = searchQuery.trim().toLowerCase();
    return installedApps.filter((app) => {
      if (activeFilter !== "all" && app.packageType !== activeFilter) {
        return false;
      }
      if (!query) return true;
      return (
        app.name.toLowerCase().includes(query) ||
        app.desktopId.toLowerCase().includes(query) ||
        (app.genericName && app.genericName.toLowerCase().includes(query)) ||
        (app.executable && app.executable.toLowerCase().includes(query))
      );
    });
  }, [installedApps, searchQuery, activeFilter]);

  const isAppInRules = (app: InstalledApp) => {
    return rules.some(
      (r) =>
        (r.desktopId && r.desktopId === app.desktopId) ||
        (r.executable && app.executable && r.executable === app.executable)
    );
  };

  return (
    <section>
      <ScreenHeader title={t("permissions")} />
      <div className="inventory-consent" data-scope={inventoryConsent?.scope ?? "unknown"}>
        <div className="inventory-scope-marker" aria-hidden="true">
          <span>{inventoryConsent?.enabled ? "ALL" : "ALLOW"}</span>
        </div>
        <div className="inventory-consent-copy">
          <p className="step-label">{t("applicationCatalog")}</p>
          <h2>{t("inventoryConsentTitle")}</h2>
          <p>{inventoryConsent?.enabled ? t("inventoryConsentEnabled") : t("inventoryConsentDisabled")}</p>
          <p className="privacy-note">{t("inventoryConsentPrivacy")}</p>
          {inventoryError && <ErrorState message={inventoryError} />}
          {inventoryLoading && <p className="loading-state">{t("loading")}</p>}
        </div>
        <button
          aria-checked={inventoryConsent?.enabled ?? false}
          aria-label={t("inventoryConsentTitle")}
          className="inventory-switch"
          disabled={!inventoryConsent || inventoryLoading || inventorySaving}
          onClick={() => void updateInventoryConsent()}
          role="switch"
          type="button"
        >
          <span className="switch-track"><span className="switch-thumb" /></span>
          <span>{inventorySaving ? t("saving") : inventoryConsent?.enabled ? t("inventoryAllowed") : t("inventoryRestricted")}</span>
        </button>
      </div>

      {error && <ErrorState message={error} />}
      {loading && <p className="loading-state">{t("loading")}</p>}
      {!loading && !error && rules.length === 0 && <p className="inline-empty">{t("noPermissions")}</p>}

      <div className="table-wrap">
        <table>
          <thead><tr><th>{t("alias")}</th><th>{t("identity")}</th><th>{t("read")}</th><th>{t("act")}</th><th>{t("launch")}</th><th /></tr></thead>
          <tbody>{!loading && rules.map((rule, index) => (
            <tr key={rule.alias}>
              <td><strong>{rule.alias}</strong><small>{rule.desktopId}</small></td>
              <td><code>{rule.executable ?? rule.snap ?? rule.flatpakId}</code></td>
              {(["read", "act", "launch"] as const).map((field) => {
                const isLaunchDisabled = field === "launch" && !rule.desktopId && !rule.launchDesktopId;
                return (
                  <td key={field}>
                    <input
                      aria-label={`${rule.alias} ${field}`}
                      type="checkbox"
                      checked={rule[field]}
                      disabled={isLaunchDisabled}
                      title={isLaunchDisabled ? "Desktop ID required for launch" : undefined}
                      onChange={() => toggle(index, field)}
                    />
                  </td>
                );
              })}
              <td><button className="secondary danger" aria-label={`${t("removeRule")}: ${rule.alias}`} type="button" onClick={() => removeRule(index)}>×</button></td>
            </tr>
          ))}</tbody>
        </table>
      </div>

      <div style={{ display: "flex", alignItems: "center", gap: "12px", marginBottom: "24px" }}>
        <button type="button" onClick={() => void save()}>{t("save")}</button>
        {saved && <span className="saved" role="status">✓</span>}
      </div>

      <section className="installed-apps-section">
        <div className="installed-apps-header">
          <h2>{t("installedApps")}</h2>
          <p>{t("installedAppsDescription")}</p>
        </div>

        <div className="apps-toolbar">
          <div className="apps-search">
            <input
              placeholder={t("searchApps")}
              value={searchQuery}
              onChange={(e) => setSearchQuery(e.target.value)}
            />
          </div>
          <div className="apps-filters">
            {(
              [
                ["all", t("filterAll")],
                ["deb", t("filterDeb")],
                ["snap", t("filterSnap")],
                ["flatpak", t("filterFlatpak")],
                ["appimage", t("filterAppImage")],
                ["wine", t("filterWine")],
                ["user", t("filterUser")],
              ] as const
            ).map(([key, label]) => (
              <button
                key={key}
                className={`filter-chip ${activeFilter === key ? "active" : ""}`}
                type="button"
                onClick={() => setActiveFilter(key)}
              >
                {label}
              </button>
            ))}
          </div>
        </div>

        {appsLoading && <p className="loading-state">{t("loading")}</p>}
        {!appsLoading && filteredApps.length === 0 && (
          <p className="inline-empty">{t("noAppsFound")}</p>
        )}

        <div className="apps-grid">
          {filteredApps.map((app) => {
            const inRules = isAppInRules(app);
            return (
              <article key={app.desktopId} className="app-card">
                <div className="app-card-top">
                  <div>
                    <div className="app-card-title">{app.name}</div>
                    {app.genericName && <div className="app-card-desc">{app.genericName}</div>}
                  </div>
                  <span className={`pkg-badge ${app.packageType}`}>{app.packageType}</span>
                </div>
                <div className="app-card-meta">
                  <div>{app.desktopId}</div>
                  {app.executable && <div><code>{app.executable}</code></div>}
                </div>
                <div className="app-card-action">
                  {inRules ? (
                    <span className="in-rules-badge">{t("inRules")}</span>
                  ) : (
                    <button
                      className="secondary"
                      type="button"
                      onClick={() => addAppToRules(app)}
                    >
                      {t("addToPermissions")}
                    </button>
                  )}
                </div>
              </article>
            );
          })}
        </div>

        <details className="manual-rule-toggle">
          <summary>{t("manualRule")}</summary>
          <form className="rule-form" onSubmit={(event) => { event.preventDefault(); addRule(); }}>
            <label><span>{t("alias")}</span><input required pattern="[a-z0-9][a-z0-9_-]{0,63}" value={alias} onChange={(event) => setAlias(event.target.value)} /></label>
            <label><span>{t("desktopId")}</span><input value={desktopId} onChange={(event) => setDesktopId(event.target.value)} /></label>
            <label><span>{t("executable")}</span><input required value={executable} onChange={(event) => setExecutable(event.target.value)} /></label>
            <button className="secondary" type="submit">{t("addRule")}</button>
          </form>
        </details>
      </section>
    </section>
  );
}
