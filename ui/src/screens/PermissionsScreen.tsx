import { useEffect, useState } from "react";
import type { ControlClient, PermissionRule } from "../control";
import type { TranslationKey } from "../i18n";
import { ErrorState, ScreenHeader } from "./shared";

export function PermissionsScreen({ client, t }: { client: ControlClient; t: (key: TranslationKey) => string }) {
  const [rules, setRules] = useState<readonly PermissionRule[]>([]);
  const [error, setError] = useState<string>();
  const [saved, setSaved] = useState(false);
  const [alias, setAlias] = useState("");
  const [desktopId, setDesktopId] = useState("");
  const [executable, setExecutable] = useState("");

  useEffect(() => {
    void client.listPermissions().then(setRules).catch((cause: unknown) => setError(String(cause)));
  }, [client]);

  const toggle = (index: number, field: "read" | "act" | "launch") => {
    setSaved(false);
    setRules((current) => current.map((rule, item) => {
      if (item !== index) return rule;
      if (field === "act" && !rule.act) return { ...rule, read: true, act: true };
      if (field === "read" && rule.read) return { ...rule, read: false, act: false };
      return { ...rule, [field]: !rule[field] };
    }));
  };

  const addRule = () => {
    if (!alias || !executable || rules.some((rule) => rule.alias === alias)) return;
    setRules((current) => [...current, {
      alias,
      desktopId: desktopId || undefined,
      executable,
      read: true,
      act: false,
      launch: Boolean(desktopId),
    }]);
    setAlias("");
    setDesktopId("");
    setExecutable("");
    setSaved(false);
  };

  const removeRule = (index: number) => {
    setRules((current) => current.filter((_rule, item) => item !== index));
    setSaved(false);
  };

  const save = async () => {
    try {
      await client.savePermissions(rules);
      setSaved(true);
    } catch (cause) {
      setError(String(cause));
    }
  };

  return (
    <section>
      <ScreenHeader title={t("permissions")} />
      {error && <ErrorState message={error} />}
      <div className="table-wrap">
        <table>
          <thead><tr><th>{t("alias")}</th><th>{t("identity")}</th><th>{t("read")}</th><th>{t("act")}</th><th>{t("launch")}</th><th /></tr></thead>
          <tbody>{rules.map((rule, index) => (
            <tr key={rule.alias}>
              <td><strong>{rule.alias}</strong><small>{rule.desktopId}</small></td>
              <td><code>{rule.executable ?? rule.snap ?? rule.flatpakId}</code></td>
              {(["read", "act", "launch"] as const).map((field) => (
                <td key={field}><input aria-label={`${rule.alias} ${field}`} type="checkbox" checked={rule[field]} onChange={() => toggle(index, field)} /></td>
              ))}
              <td><button className="secondary danger" aria-label={`${t("removeRule")}: ${rule.alias}`} type="button" onClick={() => removeRule(index)}>×</button></td>
            </tr>
          ))}</tbody>
        </table>
      </div>
      <form className="rule-form" onSubmit={(event) => { event.preventDefault(); addRule(); }}>
        <label><span>{t("alias")}</span><input required pattern="[a-z0-9][a-z0-9_-]{0,63}" value={alias} onChange={(event) => setAlias(event.target.value)} /></label>
        <label><span>{t("desktopId")}</span><input value={desktopId} onChange={(event) => setDesktopId(event.target.value)} /></label>
        <label><span>{t("executable")}</span><input required value={executable} onChange={(event) => setExecutable(event.target.value)} /></label>
        <button className="secondary" type="submit">{t("addRule")}</button>
      </form>
      <button type="button" onClick={() => void save()}>{t("save")}</button>
      {saved && <span className="saved" role="status">✓</span>}
    </section>
  );
}
