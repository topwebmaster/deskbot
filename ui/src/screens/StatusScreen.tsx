import { useEffect, useState } from "react";
import type { ControlClient, DeskbotStatus } from "../control";
import type { TranslationKey } from "../i18n";
import { Icon } from "../icons";
import { ErrorState, ScreenHeader } from "./shared";

interface Props {
  client: ControlClient;
  t: (key: TranslationKey) => string;
}

export function StatusScreen({ client, t }: Props) {
  const [status, setStatus] = useState<DeskbotStatus>();
  const [error, setError] = useState<string>();
  const [enablement, setEnablement] = useState<string>();
  const [enabling, setEnabling] = useState(false);

  useEffect(() => {
    void client.status().then(setStatus).catch((cause: unknown) => setError(String(cause)));
  }, [client]);

  const enable = async () => {
    setError(undefined);
    setEnablement(undefined);
    setEnabling(true);
    try {
      const result = await client.enableIntegration();
      setEnablement(`${result.state}: ${result.detail}`);
      setStatus(await client.status());
    } catch (cause) {
      setError(String(cause));
    } finally {
      setEnabling(false);
    }
  };

  return (
    <section>
      <ScreenHeader title={t("status")} description={t("statusDescription")} />
      {error && <ErrorState message={error} />}
      {!status ? <p>{t("loading")}</p> : (
        <>
          <div className="status-summary" data-state={status.session.state}>
            <Icon name={status.session.state} />
            <div>
              <strong>{t(status.session.state)}</strong>
              <span>{t("statusSummary")}</span>
            </div>
          </div>
          <ol className="status-chain" aria-label={t("componentChain")}>
          {(["daemon", "extension", "accessibility", "session", "mcp"] as const).map((key) => (
            <li className={`status-step ${status[key].state}`} key={key}>
              <div className="component-icon"><Icon name={key} /></div>
              <div className="status-copy">
                <p className="step-label">{t(key)}</p>
                <h2>{t(status[key].state)}</h2>
                <p>{status[key].detail}</p>
              </div>
              <div className="state-icon" title={t(status[key].state)}><Icon name={status[key].state} /></div>
            </li>
          ))}
          </ol>
          <div className="platform-strip"><span>{t("platform")}</span><strong>{status.platform}</strong></div>
        </>
      )}
      <div className="consent-card">
        <div><p className="step-label">{t("explicitConsent")}</p><h2>{t("enable")}</h2><p>{t("enableWarning")}</p></div>
        <button disabled={enabling} type="button" onClick={() => void enable()}>
          {enabling ? t("enabling") : t("enable")}
        </button>
      </div>
      {enablement && <p className="result-banner" role="status">{enablement}</p>}
    </section>
  );
}
