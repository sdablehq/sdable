import { useState } from "react";
import { Popover } from "@base-ui/react/popover";
import { usePopupContainer } from "../../components/ui/PopupContainer";
import { Segmented } from "antd";
import { SortIcon } from "../../components/ui/icons";
import type { Translation } from "../../i18n/locales";
import type { PrincipleSort } from "./principleSort";

type Props = {
  sort: PrincipleSort;
  onChange: (sort: PrincipleSort) => void;
  t: Translation;
};

export function PrincipleSortControl({ sort, onChange, t }: Props) {
  const popup = usePopupContainer();
  const [open, setOpen] = useState(false);
  const scopeOptions = [
    { value: "global", label: t.crossProjectPrinciples },
    { value: "project", label: t.currentProjectPrinciples },
  ];
  const applicationOptions = [
    { value: "base", label: t.basePrinciple },
    { value: "optional", label: t.optionalPrinciple },
  ];
  return <div className="principle-sort">
    <Popover.Root open={open} onOpenChange={setOpen}>
      <Popover.Trigger className="principle-sort__trigger" aria-label={t.principleSort} title={t.principleSort}>
        <SortIcon size={16} aria-hidden="true" />
      </Popover.Trigger>
      <Popover.Portal {...popup}>
        <Popover.Positioner align="end" sideOffset={6} className="principle-sort__positioner">
          <Popover.Popup className="principle-sort__menu" aria-label={t.principleSort}>
            <div className="principle-sort__row" role="group" aria-label={t.principleSortScope}>
              <span>{t.principleSortScope}</span>
              <Segmented size="small" value={sort.scopeFirst} options={scopeOptions}
                onChange={value => onChange({ ...sort, scopeFirst: value as PrincipleSort["scopeFirst"] })} />
            </div>
            <div className="principle-sort__row" role="group" aria-label={t.principleSortApplication}>
              <span>{t.principleSortApplication}</span>
              <Segmented size="small" value={sort.applicationFirst} options={applicationOptions}
                onChange={value => onChange({ ...sort, applicationFirst: value as PrincipleSort["applicationFirst"] })} />
            </div>
          </Popover.Popup>
        </Popover.Positioner>
      </Popover.Portal>
    </Popover.Root>
  </div>;
}
