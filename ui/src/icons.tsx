import type { SVGProps } from "react";

export type IconName =
  | "status"
  | "permissions"
  | "connections"
  | "logs"
  | "daemon"
  | "extension"
  | "accessibility"
  | "session"
  | "mcp"
  | "ready"
  | "degraded"
  | "disabled"
  | "unavailable"
  | "refresh"
  | "theme-auto"
  | "theme-light"
  | "theme-dark"
  | "search";

interface IconProps extends SVGProps<SVGSVGElement> {
  readonly name: IconName;
}

export function Icon({ name, ...props }: IconProps) {
  const strokeProps = {
    fill: "none",
    stroke: "currentColor",
    strokeLinecap: "round" as const,
    strokeLinejoin: "round" as const,
    strokeWidth: 2,
  };

  return (
    <svg aria-hidden="true" viewBox="0 0 24 24" {...props} {...strokeProps}>
      {name === "status" && (
        <>
          <circle cx="12" cy="12" r="10" stroke="none" fill="currentColor" opacity="0.15" />
          <path d="M12 2a10 10 0 1 0 10 10A10 10 0 0 0 12 2Z" />
          <path d="M12 6v6l4 2" />
        </>
      )}
      {name === "permissions" && (
        <>
          <path d="M12 2 4 5v6.5C4 17.5 7.4 22 12 22s8-4.5 8-10.5V5Z" />
          <circle cx="12" cy="10" r="2" />
          <path d="M12 12v4" />
        </>
      )}
      {name === "connections" && (
        <>
          <rect x="2" y="5" width="6" height="6" rx="2" />
          <rect x="16" y="5" width="6" height="6" rx="2" />
          <rect x="9" y="14" width="6" height="6" rx="2" />
          <path d="M5 11v3a2 2 0 0 0 2 2h2m6 0h2a2 2 0 0 0 2-2v-3M12 11v3" />
        </>
      )}
      {name === "logs" && (
        <>
          <path d="M4 4a2 2 0 0 1 2-2h8l6 6v12a2 2 0 0 1-2 2H6a2 2 0 0 1-2-2Z" />
          <path d="M14 2v6h6M8 12h8M8 16h6" />
        </>
      )}
      {name === "daemon" && (
        <>
          <rect x="3" y="4" width="18" height="16" rx="3" />
          <path d="M7 8h10M7 12h6M7 16h4M17 14v4M15 16h4" />
        </>
      )}
      {name === "extension" && (
        <path d="M19 11h-2V7a2 2 0 0 0-2-2h-4V3a1 1 0 0 0-2 0v2H5a2 2 0 0 0-2 2v4h2a1 1 0 0 1 0 2H3v4a2 2 0 0 0 2 2h4v2a1 1 0 0 0 2 0v-2h4a2 2 0 0 0 2-2v-4h2a1 1 0 0 0 0-2Z" />
      )}
      {name === "accessibility" && (
        <>
          <circle cx="12" cy="4" r="2" />
          <path d="M4 9h16M12 9v5m-4 7 4-7 4 7" />
        </>
      )}
      {name === "session" && (
        <>
          <rect x="5" y="11" width="14" height="10" rx="3" />
          <path d="M8 11V7a4 4 0 0 1 8 0v4" />
          <circle cx="12" cy="16" r="1.5" fill="currentColor" stroke="none" />
        </>
      )}
      {name === "mcp" && (
        <>
          <circle cx="12" cy="12" r="3" />
          <path d="M12 3v3m0 12v3M3 12h3m12 0h3M5.6 5.6l2.2 2.2m8.4 8.4 2.2 2.2M18.4 5.6l-2.2 2.2m-8.4 8.4-2.2 2.2" />
        </>
      )}
      {name === "ready" && (
        <>
          <circle cx="12" cy="12" r="9" />
          <path d="m8.5 12 2.5 2.5 5-5" />
        </>
      )}
      {name === "degraded" && (
        <>
          <path d="M10.3 3.6a2 2 0 0 1 3.4 0l8.1 14.5A2 2 0 0 1 20.1 21H3.9a2 2 0 0 1-1.7-2.9Z" />
          <path d="M12 9v4m0 3h.01" />
        </>
      )}
      {name === "disabled" && (
        <>
          <circle cx="12" cy="12" r="9" />
          <path d="M5.5 5.5 18.5 18.5" />
        </>
      )}
      {name === "unavailable" && (
        <>
          <circle cx="12" cy="12" r="9" />
          <path d="M8 12h8" />
        </>
      )}
      {name === "refresh" && (
        <>
          <path d="M21 4v6h-6M3 20v-6h6" />
          <path d="M19.5 9A8 8 0 0 0 5.6 6.3L3 10m18 4-2.6 3.7A8 8 0 0 1 4.5 15" />
        </>
      )}
      {name === "theme-auto" && (
        <>
          <rect x="3" y="4" width="18" height="12" rx="2" />
          <path d="M8 20h8M12 16v4" />
        </>
      )}
      {name === "theme-light" && (
        <>
          <circle cx="12" cy="12" r="4" />
          <path d="M12 2v2m0 16v2M4.9 4.9l1.4 1.4m11.4 11.4 1.4 1.4M2 12h2m16 0h2M4.9 19.1l1.4-1.4m11.4-11.4 1.4-1.4" />
        </>
      )}
      {name === "theme-dark" && (
        <path d="M12 3a9 9 0 1 0 9 9c0-.46-.04-.92-.1-1.36a5.4 5.4 0 0 1-7.54-7.54C12.92 3.04 12.46 3 12 3Z" />
      )}
      {name === "search" && (
        <>
          <circle cx="11" cy="11" r="7" />
          <path d="m20 20-3.5-3.5" />
        </>
      )}
    </svg>
  );
}

export function DeskbotMark() {
  return (
    <svg aria-hidden="true" className="deskbot-mark" viewBox="0 0 64 64">
      <defs>
        <linearGradient id="ubuntu-brand-grad" x1="0%" y1="0%" x2="100%" y2="100%">
          <stop offset="0%" stopColor="#77216F" />
          <stop offset="60%" stopColor="#5E2750" />
          <stop offset="100%" stopColor="#E95420" />
        </linearGradient>
      </defs>
      <rect width="64" height="64" rx="16" fill="url(#ubuntu-brand-grad)" />
      <rect x="8" y="8" width="48" height="48" rx="12" fill="rgba(255,255,255,0.08)" stroke="rgba(255,255,255,0.2)" strokeWidth="1.5" />
      <path d="M22 20h11c7.5 0 12 3.5 12 9.5s-4.5 9.5-12 9.5H22V20Z" fill="none" stroke="#ffffff" strokeWidth="4.5" strokeLinecap="round" strokeLinejoin="round" />
      <circle cx="17" cy="17" r="3.5" fill="#E95420" stroke="#ffffff" strokeWidth="1.5" />
      <circle cx="47" cy="47" r="3.5" fill="#33d17a" stroke="#ffffff" strokeWidth="1.5" />
    </svg>
  );
}
