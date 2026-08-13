import type { SVGProps } from "react";

type IconName =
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
  | "refresh";

interface IconProps extends SVGProps<SVGSVGElement> {
  readonly name: IconName;
}

export function Icon({ name, ...props }: IconProps) {
  const common = {
    fill: "none",
    stroke: "currentColor",
    strokeLinecap: "round" as const,
    strokeLinejoin: "round" as const,
    strokeWidth: 1.8,
  };

  return (
    <svg aria-hidden="true" viewBox="0 0 24 24" {...props} {...common}>
      {name === "status" && <><path d="M5 18V9m7 9V5m7 13v-6" /><path d="M3 21h18" /></>}
      {name === "permissions" && <><circle cx="8" cy="15" r="3" /><path d="m10.2 12.8 6.6-6.6a2.3 2.3 0 1 1 3.2 3.2l-1.2 1.2-1.6-1.6-1.5 1.5 1.6 1.6-1.8 1.8" /></>}
      {name === "connections" && <><path d="M8 12h8M5 8v8m14-8v8" /><circle cx="5" cy="6" r="2" /><circle cx="5" cy="18" r="2" /><circle cx="19" cy="6" r="2" /><circle cx="19" cy="18" r="2" /></>}
      {name === "logs" && <><path d="M6 3h9l3 3v15H6z" /><path d="M14 3v4h4M9 11h6m-6 4h6" /></>}
      {name === "daemon" && <><rect x="4" y="6" width="16" height="12" rx="2" /><path d="M8 3v3m8-3v3M8 18v3m8-3v3M2 10h2m16 0h2M2 14h2m16 0h2" /><circle cx="9" cy="12" r="1" fill="currentColor" stroke="none" /><circle cx="15" cy="12" r="1" fill="currentColor" stroke="none" /></>}
      {name === "extension" && <><path d="M8 4v4H4v4h4v4h4v4h4v-4h4v-4h-4V8h-4V4z" /></>}
      {name === "accessibility" && <><circle cx="12" cy="4" r="2" /><path d="M5 8h14m-7 0v5m-4 8 4-8 4 8" /></>}
      {name === "session" && <><circle cx="12" cy="8" r="4" /><path d="M4.5 21a7.5 7.5 0 0 1 15 0" /></>}
      {name === "mcp" && <><path d="M7 5h10v5H7zM4 14h6v5H4zm10 0h6v5h-6z" /><path d="M12 10v2m-5 0h10" /></>}
      {name === "ready" && <path d="m5 12 4 4L19 6" />}
      {name === "degraded" && <><path d="M12 4 3.5 19h17z" /><path d="M12 9v4m0 3h.01" /></>}
      {name === "disabled" && <><circle cx="12" cy="12" r="9" /><path d="m6 6 12 12" /></>}
      {name === "unavailable" && <><path d="M4 7.5a12 12 0 0 1 16 0M7 11a7.5 7.5 0 0 1 10 0m-7 3.5a3 3 0 0 1 4 0" /><path d="m5 4 14 16" /></>}
      {name === "refresh" && <><path d="M20 6v5h-5" /><path d="M18 9a7.5 7.5 0 1 0 .5 7" /></>}
    </svg>
  );
}

export function DeskbotMark() {
  return (
    <svg aria-hidden="true" className="deskbot-mark" viewBox="0 0 64 64">
      <rect width="64" height="64" rx="16" fill="currentColor" />
      <rect x="8" y="8" width="48" height="48" rx="13" fill="#16233a" stroke="#7db5ff" strokeWidth="3" />
      <path d="M20 21h12c9 0 14 4 14 11s-5 11-14 11H20V21Z" fill="none" stroke="#f4f8ff" strokeWidth="6" />
      <circle cx="17" cy="17" r="4" fill="#42d990" stroke="#0b1220" strokeWidth="2" />
      <circle cx="47" cy="47" r="4" fill="#42d990" stroke="#0b1220" strokeWidth="2" />
    </svg>
  );
}
