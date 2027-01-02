import type { SiteId } from './model';

interface IconProps {
  size?: number;
}

export function GmailIcon({ size = 22 }: IconProps) {
  return (
    <svg className="brand-icon gmail-icon" viewBox="0 0 24 24" width={size} height={size} aria-hidden="true">
      <path fill="#4285F4" d="M2 6.5V18a2 2 0 0 0 2 2h2V10.7L2 7.5Z" />
      <path fill="#34A853" d="M18 20h2a2 2 0 0 0 2-2V6.5l-4 3.2Z" />
      <path fill="#FBBC04" d="M18 5.7V10.7L22 7.5V6a2 2 0 0 0-3.2-1.6Z" />
      <path fill="#EA4335" d="M6 10.7V5.7l6 4.5 6-4.5v5L12 15.2Z" />
      <path fill="#C5221F" d="M2 6a2 2 0 0 1 3.2-1.6L6 5.7v5L2 7.5Z" />
    </svg>
  );
}

export function BrandIcon({ size = 24 }: IconProps) {
  return (
    <svg
      viewBox="0 0 24 24"
      width={size}
      height={size}
      fill="none"
      stroke="currentColor"
      strokeWidth="2"
      strokeLinecap="round"
      strokeLinejoin="round"
      aria-hidden="true"
    >
      <path d="M6 3h6a3 3 0 0 1 3 3v5a3 3 0 0 1-3 3H7l-4 3V6a3 3 0 0 1 3-3Z" />
      <path d="M15 9h3a3 3 0 0 1 3 3v9l-4-3h-5a3 3 0 0 1-3-3v-1" />
    </svg>
  );
}

function WhatsAppIcon({ size = 22 }: IconProps) {
  return (
    <svg className="brand-icon whatsapp-icon" viewBox="0 0 24 24" width={size} height={size} aria-hidden="true">
      <path
        fill="#22bd70"
        d="M12 1a10.8 10.8 0 1 1-5.3 20.2L1 23l1.6-5.8A10.8 10.8 0 0 1 12 1Z"
      />
      <path
        fill="#fff"
        d="M7 6.5q1-1 2-.2l1.3 3q.2.6-1 1.6 1.1 2.4 4 3.6l1.4-1.5q.4-.3 2.9 1.1 1.2.6.2 2.3-1.4 2.3-5.7.3-3.8-1.7-5.9-6.2-.9-2.4.8-4Z"
      />
    </svg>
  );
}

function XIcon({ size = 22 }: IconProps) {
  return (
    <svg className="brand-icon x-icon" viewBox="0 0 24 24" width={size} height={size} aria-hidden="true">
      <path
        fill="currentColor"
        fillRule="evenodd"
        d="M1 2h6.9l5.6 7.6L20 2h2.5l-7.9 9.1L23 22h-7l-6-8-7 8H.6l8.3-9.6ZM4.5 3.7l12.4 16.6h2.6L7 3.7Z"
      />
    </svg>
  );
}

function InstagramIcon({ size = 22 }: IconProps) {
  return (
    <svg className="brand-icon instagram-icon" viewBox="0 0 24 24" width={size} height={size} aria-hidden="true">
      <defs>
        <linearGradient id="instagram-rail-gradient" x1="0" x2=".7" y1="1" y2="0">
          <stop stopColor="#ffc34a" />
          <stop offset=".5" stopColor="#f44374" />
          <stop offset="1" stopColor="#a352da" />
        </linearGradient>
      </defs>
      <rect x="1" y="1" width="22" height="22" rx="6.3" fill="url(#instagram-rail-gradient)" />
      <g fill="none" stroke="#fff" strokeWidth="1.5">
        <rect x="5" y="5" width="14" height="14" rx="4" />
        <circle cx="12" cy="12" r="3.5" />
        <circle cx="16.5" cy="7.7" r=".4" />
      </g>
    </svg>
  );
}

function TelegramIcon({ size = 22 }: IconProps) {
  return (
    <svg className="brand-icon telegram-icon" viewBox="0 0 24 24" width={size} height={size} aria-hidden="true">
      <circle cx="12" cy="12" r="11" fill="#27a9e7" />
      <path
        fill="#fff"
        d="M5 11.5L18 6.2q1-.3.8 1l-2 10.5q-.2 1.3-1.6.5l-5.5-4.1 6-5-7.8 4.1-3-1q-.6-.3.1-.7Z"
      />
    </svg>
  );
}

const museIcon = new URL('./assets/muse/app-squiggle.svg?no-inline', import.meta.url).href;

export function SiteIcon({ site, size = 22 }: IconProps & { site: SiteId }) {
  switch (site) {
    case 'whatsapp':
      return <WhatsAppIcon size={size} />;
    case 'x':
      return <XIcon size={size} />;
    case 'instagram':
      return <InstagramIcon size={size} />;
    case 'muse':
      return <img className="brand-icon" src={museIcon} width={size} height={size} alt="" />;
    case 'telegram':
      return <TelegramIcon size={size} />;
  }
}

export function RefreshIcon({ size = 14 }: IconProps) {
  return (
    <svg
      className="action-icon"
      viewBox="0 0 24 24"
      width={size}
      height={size}
      fill="none"
      stroke="currentColor"
      strokeWidth="1.8"
      strokeLinecap="round"
      strokeLinejoin="round"
      aria-hidden="true"
    >
      <path d="M20 10a8 8 0 1 0-.8 6M20 4v6h-6" />
    </svg>
  );
}

export function DisconnectedIcon({ size = 20 }: IconProps) {
  return (
    <svg
      className="disconnected-icon"
      viewBox="0 0 24 24"
      width={size}
      height={size}
      fill="none"
      stroke="currentColor"
      strokeWidth="1.7"
      strokeLinecap="round"
      strokeLinejoin="round"
      aria-hidden="true"
    >
      <circle cx="12" cy="12" r="9" />
      <path d="M12 7v6M12 16.5v.1" />
    </svg>
  );
}

export function GearIcon({ size = 16 }: IconProps) {
  return (
    <svg
      className="settings-icon"
      viewBox="0 0 24 24"
      width={size}
      height={size}
      fill="none"
      stroke="currentColor"
      strokeWidth="1.7"
      strokeLinecap="round"
      strokeLinejoin="round"
      aria-hidden="true"
    >
      <circle cx="12" cy="12" r="3.3" />
      <path d="M19.4 13.5a7.8 7.8 0 0 0 0-3l2-1.5-2-3.5-2.4 1a7 7 0 0 0-2.6-1.5L14 2.5h-4l-.4 2.5A7 7 0 0 0 7 6.5l-2.4-1L2.6 9l2 1.5a7.8 7.8 0 0 0 0 3l-2 1.5 2 3.5 2.4-1a7 7 0 0 0 2.6 1.5l.4 2.5h4l.4-2.5a7 7 0 0 0 2.6-1.5l2.4 1 2-3.5-2-1.5Z" />
    </svg>
  );
}

export function ArrowLeftIcon({ size = 16 }: IconProps) {
  return (
    <svg
      viewBox="0 0 24 24"
      width={size}
      height={size}
      fill="none"
      stroke="currentColor"
      strokeWidth="1.8"
      strokeLinecap="round"
      strokeLinejoin="round"
      aria-hidden="true"
    >
      <path d="M19 12H5m6-6-6 6 6 6" />
    </svg>
  );
}

export function WorkspaceIcon({ size = 16 }: IconProps) {
  return (
    <svg
      className="workspace-icon"
      viewBox="0 0 24 24"
      width={size}
      height={size}
      fill="none"
      stroke="currentColor"
      strokeWidth="1.7"
      strokeLinecap="round"
      strokeLinejoin="round"
      aria-hidden="true"
    >
      <rect x="4" y="4" width="16" height="6" rx="2" />
      <rect x="4" y="14" width="16" height="6" rx="2" />
      <path d="M8 7h.01M8 17h.01" />
    </svg>
  );
}

export function ChevronDownIcon({ size = 12 }: IconProps) {
  return (
    <svg
      className="workspace-chevron"
      viewBox="0 0 24 24"
      width={size}
      height={size}
      fill="none"
      stroke="currentColor"
      strokeWidth="2"
      strokeLinecap="round"
      strokeLinejoin="round"
      aria-hidden="true"
    >
      <path d="m6 9 6 6 6-6" />
    </svg>
  );
}

export function CloseIcon({ size = 16 }: IconProps) {
  return (
    <svg
      viewBox="0 0 24 24"
      width={size}
      height={size}
      fill="none"
      stroke="currentColor"
      strokeWidth="1.9"
      strokeLinecap="round"
      strokeLinejoin="round"
      aria-hidden="true"
    >
      <path d="M6 6l12 12M18 6 6 18" />
    </svg>
  );
}

export function CheckIcon({ size = 14 }: IconProps) {
  return (
    <svg
      viewBox="0 0 24 24"
      width={size}
      height={size}
      fill="none"
      stroke="currentColor"
      strokeWidth="2.4"
      strokeLinecap="round"
      strokeLinejoin="round"
      aria-hidden="true"
    >
      <path d="M4 12.5l5 5L20 6.5" />
    </svg>
  );
}

export function SnippetsIcon({ size = 16 }: IconProps) {
  return (
    <svg
      className="snippets-icon"
      viewBox="0 0 24 24"
      width={size}
      height={size}
      fill="none"
      stroke="currentColor"
      strokeWidth="1.7"
      strokeLinecap="round"
      strokeLinejoin="round"
      aria-hidden="true"
    >
      <path d="M5 4h14a2 2 0 0 1 2 2v10a2 2 0 0 1-2 2H9l-5 3V6a2 2 0 0 1 2-2Z" />
      <path d="M8 9h8M8 13h5" />
    </svg>
  );
}

export function MailIcon({ size = 22 }: IconProps) {
  return (
    <svg
      className="brand-icon mail-icon"
      viewBox="0 0 24 24"
      width={size}
      height={size}
      fill="none"
      stroke="currentColor"
      strokeWidth="1.8"
      strokeLinecap="round"
      strokeLinejoin="round"
      aria-hidden="true"
    >
      <rect x="3" y="5" width="18" height="14" rx="2.5" />
      <path d="m3.8 6.8 8.2 6.2 8.2-6.2" />
    </svg>
  );
}

export function BellIcon({ size = 16 }: IconProps) {
  return (
    <svg
      className="notifications-icon"
      viewBox="0 0 24 24"
      width={size}
      height={size}
      fill="none"
      stroke="currentColor"
      strokeWidth="1.7"
      strokeLinecap="round"
      strokeLinejoin="round"
      aria-hidden="true"
    >
      <path d="M18 8a6 6 0 1 0-12 0c0 7-3 9-3 9h18s-3-2-3-9" />
      <path d="M13.73 21a2 2 0 0 1-3.46 0" />
    </svg>
  );
}
