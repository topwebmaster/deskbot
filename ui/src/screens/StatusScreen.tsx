import { useEffect, useState } from "react";
import type { ControlClient, DeskbotStatus } from "../control";
import type { TranslationKey } from "../i18n";
import { ErrorState, ScreenHeader } from "./shared";

interface Props {
  client: ControlClient;
  t: (key: TranslationKey) => string;
}

export function StatusScreen({ client, t }: Props) {
  const [status, setStatus] = useState<DeskbotStatus>();
  const [error, setError] = useState<string>();
  const [enablement, setEnablement] = useState<string>();

  useEffect(() => {
    void client.status().then(setStatus).catch((cause: unknown) => setError(String(cause)));
  }, [client]);

  const enable = async () => {
    setError(undefined);
    try {
      const result = await client.enableIntegration();
      setEnablement(`${result.state}: ${result.detail}`);
    } catch (cause) {
      setError(String(cause));
    }
  };

  return (
    <section>
      <ScreenHeader title={t("status")} description={t("mockNotice")} />
      {error && <ErrorState message={error} />}
      {!status ? <p>{t("loading")}</p> : (
        <div className="status-grid">
          {(["daemon", "extension", "accessibility", "session"] as const).map((key) => (
            <article className="status-card" key={key}>
              <div className={`status-dot ${status[key].state}`} aria-hidden="true" />
              <div><h2>{t(key)}</h2><strong>{status[key].state}</strong><p>{status[key].detail}</p></div>
            </article>
          ))}
          <article className="status-card wide"><div><h2>{t("platform")}</h2><p>{status.platform}</p></div></article>
        </div>
      )}
      <div className="consent-card">
        <div><h2>{t("enable")}</h2><p>{t("enableWarning")}</p></div>
        <button type="button" onClick={() => void enable()}>{t("enable")}</button>
      </div>
      {enablement && <p className="result-banner" role="status">{enablement}</p>}
    </section>
  );
}
