import { useCallback, useEffect, useState } from "react";
import { controlClient, type Locale } from "./control";
import { translate, type TranslationKey } from "./i18n";
import { DeskbotMark, Icon } from "./icons";
import { ConnectionsScreen } from "./screens/ConnectionsScreen";
import { LogsScreen } from "./screens/LogsScreen";
import { PermissionsScreen } from "./screens/PermissionsScreen";
import { StatusScreen } from "./screens/StatusScreen";

type Screen = "status" | "permissions" | "connections" | "logs";
type ThemeMode = "system" | "dark" | "light";

const screens: readonly Screen[] = ["status", "permissions", "connections", "logs"];

export function App() {
  const [locale, setLocale] = useState<Locale>("ru");
  const [screen, setScreen] = useState<Screen>("status");
  const [reload, setReload] = useState(0);
  const [theme, setTheme] = useState<ThemeMode>(() => {
    const saved = localStorage.getItem("deskbot-theme");
    return saved === "dark" || saved === "light" || saved === "system" ? saved : "system";
  });
  const t = useCallback((key: TranslationKey) => translate(locale, key), [locale]);

  useEffect(() => {
    document.documentElement.lang = locale;
  }, [locale]);

  useEffect(() => {
    localStorage.setItem("deskbot-theme", theme);
    if (theme === "system") {
      const isDark = window.matchMedia("(prefers-color-scheme: dark)").matches;
      document.documentElement.setAttribute("data-theme", isDark ? "dark" : "light");
      const listener = (e: MediaQueryListEvent) => {
        document.documentElement.setAttribute("data-theme", e.matches ? "dark" : "light");
      };
      const mql = window.matchMedia("(prefers-color-scheme: dark)");
      mql.addEventListener("change", listener);
      return () => mql.removeEventListener("change", listener);
    } else {
      document.documentElement.setAttribute("data-theme", theme);
    }
  }, [theme]);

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
              <span>{t(item)}</span>
            </button>
          ))}
        </nav>

        <div className="sidebar-footer">
          <div className="theme-switcher" role="group" aria-label={t("theme")}>
            <button
              type="button"
              className={theme === "system" ? "theme-btn active" : "theme-btn"}
              onClick={() => setTheme("system")}
              title={t("themeAuto")}
              aria-label={t("themeAuto")}
            >
              <Icon name="theme-auto" />
            </button>
            <button
              type="button"
              className={theme === "light" ? "theme-btn active" : "theme-btn"}
              onClick={() => setTheme("light")}
              title={t("themeLight")}
              aria-label={t("themeLight")}
            >
              <Icon name="theme-light" />
            </button>
            <button
              type="button"
              className={theme === "dark" ? "theme-btn active" : "theme-btn"}
              onClick={() => setTheme("dark")}
              title={t("themeDark")}
              aria-label={t("themeDark")}
            >
              <Icon name="theme-dark" />
            </button>
          </div>

          <label className="language-picker">
            <span>{t("language")}</span>
            <select value={locale} onChange={(event) => setLocale(event.target.value as Locale)}>
              <option value="ru">Русский</option>
              <option value="en">English</option>
            </select>
          </label>
        </div>
      </aside>
      <main className="content" key={`${screen}-${reload}`}>
        {screen === "status" && <StatusScreen client={controlClient} t={t} />}
        {screen === "permissions" && <PermissionsScreen client={controlClient} t={t} />}
        {screen === "connections" && <ConnectionsScreen client={controlClient} t={t} />}
        {screen === "logs" && <LogsScreen client={controlClient} t={t} />}
        <button className="refresh" type="button" onClick={() => setReload((value) => value + 1)}>
          <Icon name="refresh" />
          <span>{t("retry")}</span>
        </button>
      </main>
    </div>
  );
}
