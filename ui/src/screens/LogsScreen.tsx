import { useEffect, useState } from "react";
import type { AuditEntry, ControlClient } from "../control";
import type { TranslationKey } from "../i18n";
import { EmptyState, ErrorState, ScreenHeader } from "./shared";

export function LogsScreen({ client, t }: { client: ControlClient; t: (key: TranslationKey) => string }) {
  const [logs, setLogs] = useState<readonly AuditEntry[]>([]);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string>();
  useEffect(() => {
    setError(undefined);
    setLoading(true);
    void client.listAudit(200)
      .then(setLogs)
      .catch((cause: unknown) => setError(String(cause)))
      .finally(() => setLoading(false));
  }, [client]);

  return <section><ScreenHeader title={t("logs")} />{error && <ErrorState message={error} />}{loading ? <p className="loading-state">{t("loading")}</p> : !error && logs.length === 0 ? <EmptyState>{t("noLogs")}</EmptyState> : !error && <div className="log-list">{logs.map((entry) => <article key={entry.id} className={`log-row ${entry.level}`}><time>{entry.timestamp}</time><strong>{entry.operation}</strong><span>{entry.appAlias}</span><span>{entry.outcome}</span></article>)}</div>}</section>;
}
