import { useEffect, useState } from "react";
import type { ConnectionInfo, ControlClient } from "../control";
import type { TranslationKey } from "../i18n";
import { EmptyState, ErrorState, ScreenHeader } from "./shared";

export function ConnectionsScreen({ client, t }: { client: ControlClient; t: (key: TranslationKey) => string }) {
  const [connections, setConnections] = useState<readonly ConnectionInfo[]>([]);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string>();
  useEffect(() => {
    setError(undefined);
    setLoading(true);
    void client.listConnections()
      .then(setConnections)
      .catch((cause: unknown) => setError(String(cause)))
      .finally(() => setLoading(false));
  }, [client]);

  return <section><ScreenHeader title={t("connections")} />{error && <ErrorState message={error} />}{loading ? <p className="loading-state">{t("loading")}</p> : !error && connections.length === 0 ? <EmptyState>{t("noConnections")}</EmptyState> : !error && <div className="card-list">{connections.map((connection) => <article key={connection.id}><span className="badge">{connection.kind}</span><h2>{connection.executable}</h2><p>{t("process")}: {connection.pid}</p><p>{t("connected")}: {connection.connectedAt}</p>{connection.reportedClient && <small>{t("unverified")}: {connection.reportedClient}</small>}</article>)}</div>}</section>;
}
