import { useCallback, useEffect, useState } from "react";
import { controlClient, type Locale } from "./control";
import { translate, type TranslationKey } from "./i18n";
import { DeskbotMark, Icon } from "./icons";
import { ConnectionsScreen } from "./screens/ConnectionsScreen";
import { LogsScreen } from "./screens/LogsScreen";
import { PermissionsScreen } from "./screens/PermissionsScreen";
import { StatusScreen } from "./screens/StatusScreen";

type Screen = "status" | "permissions" | "connections" | "logs";

const screens: readonly Screen[] = ["status", "permissions", "connections", "logs"];

export function App() {
  const [locale, setLocale] = useState<Locale>("ru");
  const [screen, setScreen] = useState<Screen>("status");
  const [reload, setReload] = useState(0);
  const t = useCallback((key: TranslationKey) => translate(locale, key), [locale]);

  useEffect(() => {
    document.documentElement.lang = locale;
  }, [locale]);

  return (
    <div className="app-shell">
      <aside className="sidebar">
        <div className="brand">
          <DeskbotMark />
          <div>
            <strong>Deskbot</strong>
            <p>{t("appSubtitle")}</p>
          </div>
        </div>
        <nav aria-label="Deskbot">
          {screens.map((item) => (
            <button
              className={item === screen ? "nav-item active" : "nav-item"}
              key={item}
              onClick={() => setScreen(item)}
              type="button"
            >
              <Icon className="nav-icon" name={item} />
              {t(item)}
            </button>
          ))}
        </nav>
        <label className="language-picker">
          <span>{t("language")}</span>
          <select value={locale} onChange={(event) => setLocale(event.target.value as Locale)}>
            <option value="ru">Русский</option>
            <option value="en">English</option>
          </select>
        </label>
      </aside>
      <main className="content" key={`${screen}-${reload}`}>
        {screen === "status" && <StatusScreen client={controlClient} t={t} />}
        {screen === "permissions" && <PermissionsScreen client={controlClient} t={t} />}
        {screen === "connections" && <ConnectionsScreen client={controlClient} t={t} />}
        {screen === "logs" && <LogsScreen client={controlClient} t={t} />}
        <button className="refresh" type="button" onClick={() => setReload((value) => value + 1)}>
          <Icon name="refresh" />
          {t("retry")}
        </button>
      </main>
    </div>
  );
}
