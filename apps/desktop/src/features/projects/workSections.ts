import { ExploreIcon, ChangeIcon, SpaceIcon } from "../exploration/WorkObject";
import type { Translation } from "../../i18n/locales";

export const workSections = ["try", "ship", "space"] as const;

export const workSectionIcons = {
  try: ExploreIcon,
  ship: ChangeIcon,
  space: SpaceIcon,
};

export function workSectionLabels(t: Translation) {
  return { try: t.navExplore, ship: t.navDeliver, space: t.navSpaces };
}
