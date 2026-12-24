import { BoardIcon, FolderIcon, LightbulbIcon } from "../../components/ui/icons";
import type { Translation } from "../../i18n/locales";

export const workSections = ["try", "ship", "space"] as const;

export const workSectionIcons = {
  try: LightbulbIcon,
  ship: BoardIcon,
  space: FolderIcon,
};

export function workSectionLabels(t: Translation) {
  return { try: t.navExplore, ship: t.navDeliver, space: t.navSpaces };
}
