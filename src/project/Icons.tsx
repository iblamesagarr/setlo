interface IconProps {
  size?: number;
}

function baseProps(size: number) {
  return {
    width: size,
    height: size,
    viewBox: "0 0 16 16",
    fill: "none",
    stroke: "currentColor",
    strokeWidth: 1.4,
    strokeLinecap: "round" as const,
    strokeLinejoin: "round" as const,
    "aria-hidden": true,
  };
}

export function IconFiles({ size = 16 }: IconProps) {
  return (
    <svg {...baseProps(size)}>
      <path d="M2.5 4.25h4l1.5 1.5h5.5v7h-11z" />
    </svg>
  );
}

export function IconCheck({ size = 16 }: IconProps) {
  return (
    <svg {...baseProps(size)}>
      <path d="M3 8.5l3 3 7-7" />
      <rect x="1.75" y="1.75" width="12.5" height="12.5" rx="1.5" />
    </svg>
  );
}

export function IconRefs({ size = 16 }: IconProps) {
  return (
    <svg {...baseProps(size)}>
      <path d="M3.5 3h9v10h-9z" />
      <path d="M6 6h4M6 8.5h4M6 11h2.5" />
    </svg>
  );
}

export function IconHistory({ size = 16 }: IconProps) {
  return (
    <svg {...baseProps(size)}>
      <circle cx="8" cy="8" r="5.75" />
      <path d="M8 4.75V8l2.25 1.5" />
    </svg>
  );
}

export function IconFolderOpen({ size = 15 }: IconProps) {
  return (
    <svg {...baseProps(size)}>
      <path d="M2 5h4.2l1.3 1.4H14v1.8L12.6 12.5H2.8L2 8.2z" />
    </svg>
  );
}

export function IconFolder({ size = 14 }: IconProps) {
  return (
    <svg {...baseProps(size)}>
      <path d="M2 4h4l1.3 1.3H14v7.2H2z" />
    </svg>
  );
}

export function IconFile({ size = 14 }: IconProps) {
  return (
    <svg {...baseProps(size)}>
      <path d="M4 2.25h5.5L12 4.75v9H4z" />
      <path d="M9.5 2.25v2.5H12" />
    </svg>
  );
}

export function IconChevronLeft({ size = 13 }: IconProps) {
  return (
    <svg {...baseProps(size)}>
      <path d="M10 3.5L5.5 8 10 12.5" />
    </svg>
  );
}

export function IconChevronRight({ size = 12 }: IconProps) {
  return (
    <svg {...baseProps(size)}>
      <path d="M6 3.5L10.5 8 6 12.5" />
    </svg>
  );
}

export function IconChevronDown({ size = 12 }: IconProps) {
  return (
    <svg {...baseProps(size)}>
      <path d="M3.5 6L8 10.5 12.5 6" />
    </svg>
  );
}

export function IconClose({ size = 12 }: IconProps) {
  return (
    <svg {...baseProps(size)}>
      <path d="M4 4l8 8M12 4l-8 8" />
    </svg>
  );
}

export function IconRefresh({ size = 14 }: IconProps) {
  return (
    <svg {...baseProps(size)}>
      <path d="M13 8a5 5 0 1 1-1.5-3.6L13 6" />
      <path d="M13 2.5V6H9.5" />
    </svg>
  );
}

export function IconPanelLeft({ size = 15 }: IconProps) {
  return (
    <svg {...baseProps(size)}>
      <rect x="2" y="2.75" width="12" height="10.5" rx="1" />
      <path d="M6 2.75v10.5" />
    </svg>
  );
}

export function IconPanelRight({ size = 15 }: IconProps) {
  return (
    <svg {...baseProps(size)}>
      <rect x="2" y="2.75" width="12" height="10.5" rx="1" />
      <path d="M10 2.75v10.5" />
    </svg>
  );
}

export function IconPlay({ size = 13 }: IconProps) {
  return (
    <svg {...baseProps(size)}>
      <path d="M4.5 3l8 5-8 5z" fill="currentColor" stroke="none" />
    </svg>
  );
}

export function IconStop({ size = 12 }: IconProps) {
  return (
    <svg {...baseProps(size)}>
      <rect x="3.5" y="3.5" width="9" height="9" fill="currentColor" stroke="none" />
    </svg>
  );
}

export function IconPlus({ size = 13 }: IconProps) {
  return (
    <svg {...baseProps(size)}>
      <path d="M8 3.25v9.5M3.25 8h9.5" />
    </svg>
  );
}

export function IconMinus({ size = 13 }: IconProps) {
  return (
    <svg {...baseProps(size)}>
      <path d="M3.25 8h9.5" />
    </svg>
  );
}

export function IconRotate({ size = 13 }: IconProps) {
  return (
    <svg {...baseProps(size)}>
      <path d="M12.5 8a4.5 4.5 0 1 1-1.6-3.45" />
      <path d="M12.5 2.75v3h-3" />
    </svg>
  );
}

export function IconSearch({ size = 13 }: IconProps) {
  return (
    <svg {...baseProps(size)}>
      <circle cx="7.25" cy="7.25" r="4" />
      <path d="M10.25 10.25L13.5 13.5" />
    </svg>
  );
}

export function IconDownload({ size = 13 }: IconProps) {
  return (
    <svg {...baseProps(size)}>
      <path d="M8 2.5v7.5M5 7.25L8 10.25l3-3M2.75 13h10.5" />
    </svg>
  );
}

export function IconLayoutSingle({ size = 13 }: IconProps) {
  return (
    <svg {...baseProps(size)}>
      <rect x="3.5" y="2.25" width="9" height="11.5" rx="0.75" />
    </svg>
  );
}

export function IconLayoutContinuous({ size = 13 }: IconProps) {
  return (
    <svg {...baseProps(size)}>
      <rect x="3.5" y="1.75" width="9" height="5.25" rx="0.75" />
      <rect x="3.5" y="9" width="9" height="5.25" rx="0.75" />
    </svg>
  );
}

export function IconFullscreen({ size = 13 }: IconProps) {
  return (
    <svg {...baseProps(size)}>
      <path d="M2.5 6V2.5H6M10 2.5h3.5V6M13.5 10v3.5H10M6 13.5H2.5V10" />
    </svg>
  );
}

export function IconBrandMark({ size = 20 }: IconProps) {
  return (
    <svg
      width={size}
      height={size}
      viewBox="0 0 24 24"
      fill="none"
      aria-hidden="true"
    >
      <defs>
        <linearGradient id="setloGlassMark" x1="0" y1="0" x2="24" y2="24" gradientUnits="userSpaceOnUse">
          <stop offset="0%" stopColor="var(--glass-blue)" />
          <stop offset="100%" stopColor="var(--accent)" />
        </linearGradient>
      </defs>
      <rect x="1.5" y="1.5" width="21" height="21" rx="6" fill="url(#setloGlassMark)" />
      <rect
        x="2"
        y="2"
        width="20"
        height="20"
        rx="5.5"
        stroke="rgba(255,255,255,0.48)"
        strokeWidth="1"
      />
      <path
        d="M8.5 16.5c.8.8 2 1.2 3.5 1.2 2 0 3.3-.9 3.3-2.3 0-1.3-.9-1.9-3-2.3-1.8-.3-2.8-.8-2.8-1.9 0-1.1 1-1.9 2.6-1.9 1.1 0 2 .3 2.7.9"
        stroke="#ffffff"
        strokeWidth="1.9"
        strokeLinecap="round"
      />
    </svg>
  );
}

export function IconJump({ size = 13 }: IconProps) {
  return (
    <svg {...baseProps(size)}>
      <circle cx="8" cy="8" r="4.75" />
      <path d="M8 1.75v2M8 12.25v2M1.75 8h2M12.25 8h2" />
      <circle cx="8" cy="8" r="1.25" fill="currentColor" stroke="none" />
    </svg>
  );
}

export function IconCheckSimple({ size = 13 }: IconProps) {
  return (
    <svg {...baseProps(size)}>
      <path d="M3 8.5l3 3 7-7" />
    </svg>
  );
}

export function IconFilePlus({ size = 14 }: IconProps) {
  return (
    <svg {...baseProps(size)}>
      <path d="M4 2.25h5.25L12 5v8.75H4z" />
      <path d="M9.25 2.25V5H12" />
      <path d="M8 7.5v4M6 9.5h4" />
    </svg>
  );
}

export function IconCommand({ size = 14 }: IconProps) {
  return (
    <svg {...baseProps(size)}>
      <circle cx="8" cy="8" r="5.5" />
      <path d="M6.5 6.25h3M6.5 9.75h3M8 5.25v5.5" />
    </svg>
  );
}

export function IconSliders({ size = 14 }: IconProps) {
  return (
    <svg {...baseProps(size)}>
      <path d="M2.5 5h11M2.5 11h11" />
      <circle cx="5.5" cy="5" r="1.5" fill="var(--paper)" />
      <circle cx="10.5" cy="11" r="1.5" fill="var(--paper)" />
    </svg>
  );
}

export function IconSun({ size = 14 }: IconProps) {
  return (
    <svg {...baseProps(size)}>
      <circle cx="8" cy="8" r="2.75" />
      <path d="M8 2v1.5M8 12.5V14M2 8h1.5M12.5 8H14M3.75 3.75l1 1M11.25 11.25l1 1M12.25 3.75l-1 1M4.75 11.25l-1 1" />
    </svg>
  );
}

export function IconMoon({ size = 14 }: IconProps) {
  return (
    <svg {...baseProps(size)}>
      <path d="M12.5 9.75A5 5 0 0 1 6.25 3.5a5 5 0 1 0 6.25 6.25z" />
    </svg>
  );
}

export function IconTable({ size = 14 }: IconProps) {
  return (
    <svg {...baseProps(size)}>
      <rect x="2" y="3" width="12" height="10" rx="1" />
      <path d="M2 6.5h12M6.5 3v10" />
    </svg>
  );
}

export function IconFullscreenExit({ size = 13 }: IconProps) {
  return (
    <svg {...baseProps(size)}>
      <path d="M6 2.5V6H2.5M10 2.5V6h3.5M13.5 10H10v3.5M2.5 10H6v3.5" />
    </svg>
  );
}

export function IconUpload({ size = 14 }: IconProps) {
  return (
    <svg {...baseProps(size)}>
      <path d="M8 10.5V3M5 5.75L8 2.75l3 3M2.75 13h10.5" />
    </svg>
  );
}

export function IconEdit({ size = 12 }: IconProps) {
  return (
    <svg {...baseProps(size)}>
      <path d="M10.75 2.75l2.5 2.5-7.75 7.75H3v-2.5z" />
      <path d="M9 4.5l2.5 2.5" />
    </svg>
  );
}

export function IconTrash({ size = 12 }: IconProps) {
  return (
    <svg {...baseProps(size)}>
      <path d="M3 4.25h10M6.25 4.25V2.75h3.5v1.5M4.5 4.25l.7 9h5.6l.7-9" />
    </svg>
  );
}

export function IconArchive({ size = 14 }: IconProps) {
  return (
    <svg {...baseProps(size)}>
      <rect x="2" y="3" width="12" height="3" rx="0.75" />
      <path d="M3 6v6.5A1 1 0 0 0 4 13.5h8a1 1 0 0 0 1-1V6" />
      <path d="M6.25 9h3.5" />
    </svg>
  );
}

export function IconUndo({ size = 12 }: IconProps) {
  return (
    <svg {...baseProps(size)}>
      <path d="M4 6h5.5a3.25 3.25 0 1 1 0 6.5H6.5" />
      <path d="M6.25 3.5L3.5 6l2.75 2.5" />
    </svg>
  );
}

export function IconList({ size = 13 }: IconProps) {
  return (
    <svg {...baseProps(size)}>
      <path d="M6 4.25h7.25M6 8h7.25M6 11.75h7.25" />
      <circle cx="3" cy="4.25" r="0.8" fill="currentColor" stroke="none" />
      <circle cx="3" cy="8" r="0.8" fill="currentColor" stroke="none" />
      <circle cx="3" cy="11.75" r="0.8" fill="currentColor" stroke="none" />
    </svg>
  );
}

export function IconListOrdered({ size = 13 }: IconProps) {
  return (
    <svg {...baseProps(size)}>
      <path d="M6.5 4.25h6.75M6.5 8h6.75M6.5 11.75h6.75" />
      <path d="M2.75 4.75V2.75M2.25 4.75h1M2.25 8.5h1.5M2.25 11.75h1.5" />
    </svg>
  );
}

export function IconImage({ size = 13 }: IconProps) {
  return (
    <svg {...baseProps(size)}>
      <rect x="2.25" y="3" width="11.5" height="10" rx="1" />
      <circle cx="5.75" cy="6.25" r="1.1" />
      <path d="M2.5 11.25l3.25-3 2.5 2.25 2.25-2 3 2.75" />
    </svg>
  );
}

export function IconBolt({ size = 12 }: IconProps) {
  return (
    <svg {...baseProps(size)}>
      <path d="M9 1.75L3.5 8.75h4.25L7 14.25l5.5-7H8.25z" />
    </svg>
  );
}

export function IconFolderPlus({ size = 14 }: IconProps) {
  return (
    <svg {...baseProps(size)}>
      <path d="M2 4.25h4l1.3 1.3H14v7.2H2z" />
      <path d="M8 7.5v3.5M6.25 9.25h3.5" />
    </svg>
  );
}

export function IconPackage({ size = 14 }: IconProps) {
  return (
    <svg {...baseProps(size)}>
      <path d="M8 1.75L13.5 4.75v6.5L8 14.25l-5.5-3v-6.5z" />
      <path d="M2.5 4.75L8 7.75l5.5-3M8 7.75v6.5" />
    </svg>
  );
}

export function IconDatabase({ size = 13 }: IconProps) {
  return (
    <svg {...baseProps(size)}>
      <ellipse cx="8" cy="4" rx="5" ry="1.8" />
      <path d="M3 4v4c0 1 2.2 1.8 5 1.8s5-.8 5-1.8V4" />
      <path d="M3 8v4c0 1 2.2 1.8 5 1.8s5-.8 5-1.8V8" />
    </svg>
  );
}

export function IconSpell({ size = 13 }: IconProps) {
  return (
    <svg {...baseProps(size)}>
      <path d="M3 10.5L6 3l3 7.5M4.1 8h3.8" />
      <path d="M10.25 6.5l1.5 1.75L14 5.5" />
      <path d="M2.5 13c1-.8 2 .8 3 0s2 .8 3 0 2 .8 3 0" />
    </svg>
  );
}

export function IconDiff({ size = 13 }: IconProps) {
  return (
    <svg {...baseProps(size)}>
      <rect x="2" y="2.5" width="5.25" height="11" rx="0.8" />
      <rect x="8.75" y="2.5" width="5.25" height="11" rx="0.8" />
      <path d="M3.75 6h1.75M10.5 6h1.75M10.5 9h1.75" />
    </svg>
  );
}
