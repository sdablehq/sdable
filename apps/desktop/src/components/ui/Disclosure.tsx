import type { ComponentProps } from "react";
import { ChevronDownIcon } from "./icons";
import "./Disclosure.scss";

export function DisclosureChevron({ size = 14 }: { size?: number }) {
  return <ChevronDownIcon className="disclosure-chevron" size={size} aria-hidden="true" />;
}

export function DisclosureSummary({ children, className = "", reveal = "always", ...props }: ComponentProps<"summary"> & {
  reveal?: "always" | "hover";
}) {
  return <summary {...props} className={`disclosure-summary ${className}`} data-disclosure-reveal={reveal}>
    {children}
    <DisclosureChevron />
  </summary>;
}
