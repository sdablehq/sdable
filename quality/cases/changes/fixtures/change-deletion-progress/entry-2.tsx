import type {CapabilityDecision,RunningRuntimeActivity} from "@desktop/types/projection";
import type {ChangeLifecycleOperation} from "@desktop/features/projects/changeLifecycle";
import {changeRuntimeFixture} from "../../../../fixtures/data/domain-data";
declare const window: Window & {deleted:boolean;renderActions:(stop:"allowed"|"satisfied",activity?:RunningRuntimeActivity["kind"],attention?:boolean,deletion?:"allowed"|"blocked",pendingOperation?:ChangeLifecycleOperation|null)=>void};

      import { useState } from 'react';
      import { ChangeLifecycleActions } from '@desktop/features/projects/ChangeLifecycleActions';
      import { zhCN } from '@desktop/i18n/locales/zh-CN';
export function ActionsFixture() {
      const [input, setInput] = useState<Parameters<typeof window.renderActions>>(['satisfied']);
      const [stop, activity = 'idle', attention = false, deletion = 'allowed', pendingOperation = null] = input;
      window.renderActions = (...next) => setInput(next);
      const blocked: CapabilityDecision = {status: 'blocked', reason: 'cleanupPending'};
      return (<ChangeLifecycleActions
        runtime={changeRuntimeFixture({integrity: {status: 'healthy'}, state: {stage: 'running', activity: {kind: activity}, attention: attention ? {interactionIds:['question']} : null, notices: attention ? ['attention'] : []},
          capabilities: {...changeRuntimeFixture({state:{stage:'done'}}).capabilities,stop: {status: stop}, delete: deletion === 'blocked' ? blocked : {status: deletion}, remove: {status: 'notApplicable'}, resume: blocked}})}
        change={{id:"c",projectId:"p",revision:1}} draftRunnable={false} onStart={()=>{}} onRecoverStartup={()=>{}} onRework={()=>{}} t={zhCN} pendingOperation={pendingOperation} deleting={false} onDelete={() => { window.deleted = true; }} />);

}
