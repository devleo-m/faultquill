import type { ReactNode } from "react";

export type IconName =
  | "camera"
  | "pen"
  | "flag"
  | "play"
  | "power"
  | "close"
  | "trash"
  | "check"
  | "alert"
  | "undo"
  | "selection";

const paths: Record<IconName, ReactNode> = {
  camera: (
    <>
      <path d="M8 5h8l2 3h2a2 2 0 0 1 2 2v9a2 2 0 0 1-2 2H4a2 2 0 0 1-2-2v-9a2 2 0 0 1 2-2h2z" />
      <circle cx="12" cy="14" r="3" />
    </>
  ),
  pen: (
    <>
      <path d="m14.5 5.5 4 4M4 20l4.5-1 12-12a2.8 2.8 0 0 0-4-4l-12 12L4 20Z" />
      <path d="M12 20h8" />
    </>
  ),
  flag: (
    <>
      <path d="M5 21V3m0 1c5-4 9 4 15 0v10c-6 4-10-4-15 0" />
    </>
  ),
  play: <path d="m8 5 12 7-12 7z" />,
  power: <path d="M12 3v9M7 5.5a8 8 0 1 0 10 0" />,
  close: <path d="m6 6 12 12M18 6 6 18" />,
  trash: <path d="M4 7h16M9 7V4h6v3M6 7l1 13h10l1-13M10 10v7m4-7v7" />,
  check: <path d="m5 12 4 4L19 6" />,
  alert: (
    <>
      <circle cx="12" cy="12" r="9" />
      <path d="M12 7v6m0 4h.01" />
    </>
  ),
  undo: <path d="M9 5 4 10l5 5M4 10h10a6 6 0 0 1 0 12" />,
  selection: (
    <path d="M9 3H5a2 2 0 0 0-2 2v4m12-6h4a2 2 0 0 1 2 2v4M3 15v4a2 2 0 0 0 2 2h4m12-6v4a2 2 0 0 1-2 2h-4" />
  ),
};

/** Decorative only. The owning button or status supplies the accessible name. */
export function Icon({ name }: { name: IconName }) {
  return (
    <svg
      className="fq-icon"
      width="16"
      height="16"
      viewBox="0 0 24 24"
      fill="none"
      stroke="currentColor"
      strokeWidth="1.8"
      strokeLinecap="round"
      strokeLinejoin="round"
      aria-hidden="true"
      focusable="false"
    >
      {paths[name]}
    </svg>
  );
}

export function BrandMark() {
  return (
    <img
      className="fq-brand-mark"
      src="/icons/faultquill-mark.svg"
      width="28"
      height="28"
      alt=""
      aria-hidden="true"
      draggable={false}
    />
  );
}
