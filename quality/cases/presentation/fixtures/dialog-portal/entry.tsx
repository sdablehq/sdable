import { render } from "vitest-browser-react/pure";
import type {ChangeGitGraph} from "@desktop/types/change";
import { mockIPC } from "@tauri-apps/api/mocks";
import { useState } from "react";
import { DraftGitSummary } from "@desktop/features/projects/ChangeDetailWorkspace";
import { Dialog, DialogCloseButton } from "@desktop/components/ui/Dialog";
declare const window: Window & { unmountOwner: () => void; openLocked: () => void };
export function mountFixture(container: HTMLElement) {

localStorage.setItem("sdable.locale", "en-US");
const commit = (index: number) => index.toString(16).padStart(8, "0").padEnd(40, "0");
mockIPC(async ():Promise<ChangeGitGraph> => ({observationReachable:true,truncated:false,
      refName: "main", currentCommit: commit(0), observationCommit: commit(99), commitsAhead: 99, dirty: false,
      commits: Array.from({length: 100}, (_, i) => ({commit: commit(i), summary: "Commit " + i, current: i === 0, observed: i === 99}))
    }), { shouldMockEvents: true });
function Harness() {
      const [mounted, setMounted] = useState(true);
      const [locked, setLocked] = useState(false);
      window.unmountOwner = () => setMounted(false);
      window.openLocked = () => setLocked(true);
      return mounted && <div className="detail-workspace"><div className="stage-book__workspace" style={{height: 220, width: 400, margin: 60, overflow: "hidden", transform: "translateY(1px)"}}>
        <div className="stage-book__page"><div className="stage-book__page-scroll"><div className="stage-book__page-content"><DraftGitSummary projectId="p" changeId="test" revision={1} /></div></div></div>
        {locked && <Dialog><section role="dialog" className="confirmation-card"><DialogCloseButton label="Locked close" disabled onClick={() => setLocked(false)} />Busy</section></Dialog>}
      </div></div>;
    }
return render(<Harness />, { container });
}
