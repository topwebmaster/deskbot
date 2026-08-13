import type { ReactNode } from "react";

export function ScreenHeader({ title, description }: { title: string; description?: string }) {
  return (
    <header className="screen-header">
      <p className="eyebrow">{document.documentElement.lang === "ru" ? "Контур управления Deskbot" : "Deskbot control plane"}</p>
      <h1>{title}</h1>
      {description && <p>{description}</p>}
    </header>
  );
}

export function EmptyState({ children }: { children: ReactNode }) {
  return <div className="empty-state">{children}</div>;
}

export function ErrorState({ message }: { message: string }) {
  return <div className="error-state" role="alert">{message}</div>;
}
