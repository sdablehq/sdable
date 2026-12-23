import type { CSSProperties } from "react";
import { brandTypeface, lockups, mark } from "@sdable/brand/lockup.ts";
import "./BrandLockup.scss";

type Placement = "workspace" | "projects" | "guide";

function metrics(placement: Placement) {
  const { size, gap, type, tracking, weight } = lockups[placement];
  return {
    "--brand-size": `${size}px`,
    "--brand-gap": `${gap}px`,
    "--brand-type": type,
    "--brand-top": mark.top / mark.size,
    "--brand-bottom": (mark.size - mark.bottom) / mark.size,
    fontFamily: brandTypeface,
    letterSpacing: tracking,
    fontWeight: weight,
    ...(placement === "guide" && {
      "--compact-size": `${lockups.compact.size}px`,
      "--compact-gap": `${lockups.compact.gap}px`,
      "--compact-type": lockups.compact.type,
    }),
  } satisfies CSSProperties & Record<string, string | number>;
}

export function BrandLockup({ placement, label, folded = false }: {
  placement: Placement;
  label: string;
  folded?: boolean;
}) {
  return <span className="brand-lockup" data-placement={placement} data-folded={folded} style={metrics(placement)}>
    <img src="/assets/icons/brand/sdable-mark-gradient-dark.svg" alt={folded ? label : ""} />
    <strong>{label}</strong>
  </span>;
}
