import type { Role } from "../bindings";

interface RoleIconProps {
  role: Role | "all";
  className?: string;
}

/** Crisp geometric lane icons (All / Top / Jungle / Mid / ADC / Support). */
export function RoleIcon({ role, className = "h-3.5 w-3.5" }: RoleIconProps) {
  switch (role) {
    case "all":
      return (
        <svg viewBox="0 0 16 16" fill="none" className={className} stroke="currentColor" strokeWidth="1.5">
          <path d="M8 2v12M2 8h12M3.8 3.8l8.4 8.4M12.2 3.8l-8.4 8.4" strokeLinecap="round" />
        </svg>
      );
    case "top":
      return (
        <svg viewBox="0 0 16 16" fill="currentColor" className={className}>
          <path d="M2 2h10l-2.2 2.2H4.2v5.6L2 12V2z" />
          <path d="M14 14H6l2.2-2.2h3.6V8.2L14 6v8z" opacity="0.3" />
          <rect x="6.5" y="6.5" width="3" height="3" opacity="0.3" />
        </svg>
      );
    case "jungle":
      return (
        <svg viewBox="0 0 16 16" fill="currentColor" className={className}>
          <path d="M8 2c1.2 2.2 1.8 4.4 1.8 6.5 0 1.8-.6 3.5-1.8 5.5-1.2-2-1.8-3.7-1.8-5.5C6.2 6.4 6.8 4.2 8 2z" />
          <path d="M3.2 5.2c1.6.9 2.7 2.3 3.1 4.2-1.9-.4-3.2-1.5-3.9-3.1l.8-1.1z" />
          <path d="M12.8 5.2c-1.6.9-2.7 2.3-3.1 4.2 1.9-.4 3.2-1.5 3.9-3.1l-.8-1.1z" />
        </svg>
      );
    case "mid":
      return (
        <svg viewBox="0 0 16 16" fill="currentColor" className={className}>
          <path d="M12.2 2H14v1.8L3.8 14H2v-1.8L12.2 2z" />
          <path d="M2 2h5.2L5 4.2H4.2V5L2 7.2V2z" opacity="0.3" />
          <path d="M14 14H8.8l2.2-2.2h.8V11l2.2-2.2V14z" opacity="0.3" />
        </svg>
      );
    case "adc":
      return (
        <svg viewBox="0 0 16 16" fill="currentColor" className={className}>
          <path d="M14 14H4l2.2-2.2h5.6V6.2L14 4v10z" />
          <path d="M2 2h8L7.8 4.2H4.2v3.6L2 10V2z" opacity="0.3" />
          <rect x="6.5" y="6.5" width="3" height="3" opacity="0.3" />
        </svg>
      );
    case "support":
      return (
        <svg viewBox="0 0 16 16" fill="currentColor" className={className}>
          <path d="M8 2.2l1.6 2.8-1.6 2-1.6-2L8 2.2z" />
          <path d="M2 5.4h3.6l1.2 2.2-1.6 1.6L2 5.4z" />
          <path d="M14 5.4h-3.6L9.2 7.6l1.6 1.6L14 5.4z" />
          <path d="M8 8.2l1.4 5.6H6.6L8 8.2z" />
        </svg>
      );
  }
}
