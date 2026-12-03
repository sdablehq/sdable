import { render } from "vitest-browser-react/pure";
import type {DefinitionRevision} from "@desktop/types/change";
import type {ChangeRuntimeState} from "@desktop/types/projection";
import type {Locale} from "@desktop/i18n/locales";
import type {ChangeDetailTabId} from "@desktop/features/projects/changeDetailPresentation";
import {changeFixture,changeRuntimeFixture} from "../../../../fixtures/data/domain-data";
import { StrictMode, useState } from "react";
import { ChangeDetailStatus } from "@desktop/features/projects/ChangeDetailStatus";
type View={id:string;state:ChangeRuntimeState|null;locale:Locale;activeTab:ChangeDetailTabId;revision:DefinitionRevision|null;healthy:boolean;mounted:boolean};
declare const window: Window & {updateStatus:(patch:Partial<View>)=>void};
export function mountFixture(container: HTMLElement) {


function Harness() {
        const [view, setView] = useState<View>({ id: "a", state: null, locale: "zh-CN", activeTab: "definition", revision: null, healthy: true, mounted: true });
        window.updateStatus = patch => setView(value => ({ ...value, ...patch }));
        return <><div id="summary">{view.mounted && <ChangeDetailStatus
          change={changeFixture({id:view.id,projectId:"p",stage:"Draft",definitionRevision:view.revision})}
          runtime={view.state ? changeRuntimeFixture({state:view.state,integrity:view.healthy ? {status:"healthy"} : {status:"inconsistent",violations:[]}}) : null}
          locale={view.locale} onNavigate={activeTab => setView(value => ({ ...value, activeTab }))}
        />}</div><main data-tab={view.activeTab}>Detail content</main></>;
      }
return render(<StrictMode><Harness /></StrictMode>, { container });
}
