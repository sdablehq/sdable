import { createContext, useContext, type RefObject } from "react";

// Portals mounted on document.body are inert behind a native modal dialog.
// Work surfaces can opt into a local portal root without moving their contents.
export const PopupContainer = createContext<RefObject<HTMLDivElement | null> | undefined>(undefined);
export function usePopupContainer() {
  const container = useContext(PopupContainer);
  return container ? { container } : {};
}
