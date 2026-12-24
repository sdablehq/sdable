import type { PropsWithChildren } from "react";
import { BrandLockup } from "../../components/ui/BrandLockup";
import { Dialog } from "../../components/ui/Dialog";

type Props = PropsWithChildren<{ brand: string; labelledBy: string }>;

export function FirstUseGuideDialog({ brand, children, labelledBy }: Props) {
  return <Dialog forceModal labelledBy={labelledBy} className="first-use-guide-dialog">
    <div className="first-use-guide">
      <div className="first-use-guide__card">
        <aside className="first-use-guide__brand">
          <BrandLockup placement="guide" label={brand} />
        </aside>
        {children}
      </div>
    </div>
  </Dialog>;
}
