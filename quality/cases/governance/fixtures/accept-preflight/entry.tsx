import { mockIPC } from "@tauri-apps/api/mocks";
import { emit } from "@tauri-apps/api/event";
import "@desktop/styles/app.scss";
import "@desktop/styles/appearance.scss";
import "@desktop/styles/button-surfaces.scss";
import type {AcceptExecution} from "@desktop/types/change";
import type {AcceptPendingCommand} from "@desktop/features/projects/acceptExecution";
import type {ChangeLifecycleOperationMap} from "@desktop/features/projects/changeLifecycle";
import {acceptPreflightFixture,changeRuntimeFixture} from "../../../../fixtures/data/domain-data";
import {fixture} from "./state";
import type {CheckItem} from "@desktop/types/checks";
import {EnvironmentCheckList} from "@desktop/components/ui/EnvironmentCheckList";
const options = new URLSearchParams(location.search);
const initiallyPaused = options.get("paused") === "true";
const observeNotifications = options.get("notifications") === "true";
import {ErrorNotifications} from "@desktop/components/ui/ErrorNotifications";

      import React, {useState} from 'react';
      import {createRoot} from 'react-dom/client';
      import {ChangeLifecycleActions} from '@desktop/features/projects/ChangeLifecycleActions';
      import {AcceptInteractionProvider} from '@desktop/features/projects/AcceptInteraction';
      import {executeQualifiedAccept} from '@desktop/features/projects/acceptExecution';
      import {createTypedActionDispatcher} from '@desktop/actions/dispatcher';
      import {zhCN} from '@desktop/i18n/locales/zh-CN';
      import {enUS} from '@desktop/i18n/locales/en-US';
      import {setProjectionExitPaused} from '@desktop/actions/readAdmission';
      import {subscribeProjectionSignals} from '@desktop/actions/subscriptions';
      mockIPC(() => undefined, { shouldMockEvents: true });
      fixture.observedSignals=[];
      fixture.backendSignal=null;
      let revision = 0;
      subscribeProjectionSignals(
        signal => fixture.observedSignals.push(signal),
        () => {
          fixture.backendSignal = async payload => {
            revision = Math.max(revision, payload.revision);
            await emit("sdable-projection-invalidated", payload);
          };
        },
      );
      fixture.signal = async (fields = {}) => {
        if (fields.reason === "visibility") {
          document.dispatchEvent(new Event("visibilitychange"));
          return;
        }
        await emit("sdable-projection-invalidated", {
          revision: ++revision,
          domain: "change", projectId: "project", resourceId: null,
          ...fields,
        });
      };
      fixture.pauseReads=setProjectionExitPaused;
      if (initiallyPaused) setProjectionExitPaused(true);
      fixture.preparations=[]; fixture.discards=[]; fixture.reworks=[]; fixture.pendingChecks=[]; fixture.commands=[]; fixture.progressReads=[]; fixture.errors=[]; fixture.pendingAcceptCommands=[];

      function Fixture() {
        const [english,setEnglish]=useState(false); fixture.setEnglish=setEnglish;
        const t=english?enUS:zhCN;
        const [revision,setRevision]=useState(1), [mounted,setMounted]=useState(true);
        const [project,setProject]=useState("project"), [ids,setIds]=useState(["dirty","clean","dirty"]);
        fixture.changeProject=setProject;fixture.changeIds=setIds;
        const [environment,setEnvironment]=useState<CheckItem[]|null>(null);fixture.showEnvironment=setEnvironment;
        const [externalFocus,setExternalFocus]=useState(false);fixture.showExternalFocus=setExternalFocus;
        const [,setDraft]=useState(false), [operations,setOperations]=useState<ChangeLifecycleOperationMap>({}), [execution,setExecution]=useState<AcceptExecution|null>(null);
        fixture.publishExecution=setExecution;
        const [pendingCommands,setPendingCommands]=useState<AcceptPendingCommand[]>([]);
        const operationRef=React.useRef<ChangeLifecycleOperationMap>({});
        fixture.changeRevision=setRevision; fixture.show=setMounted; fixture.draft=setDraft;
        const unexpected=()=>{throw Error("Unexpected fixture action");};
        const dispatch=createTypedActionDispatcher({actionExecutionNext:unexpected,approveAndRun:unexpected,previewCapture:unexpected,acceptChange:async({change,preflight,preparationId})=>{await executeQualifiedAccept(change,preflight,t.acceptBasisChanged,preparationId,()=>{},command=>{fixture.pendingAcceptCommands.push(command);setPendingCommands(value=>[...value,command]);});}});
        const content = <AcceptInteractionProvider t={t} desktop={true} projectId={project} operations={operations} observationPhaseFor={target=>pendingCommands.some(command=>command.changeId===target.id)?"commandPending":execution?.changeId===target.id?"execution":"qualification"} executionFor={target=>execution?.changeId===target.id?execution:null}
          begin={(id,operation)=>{if(operationRef.current[id])return false; operationRef.current={...operationRef.current,[id]:operation};setOperations(operationRef.current);return true;}}
          finish={(id)=>{const next={...operationRef.current};delete next[id];operationRef.current=next;setOperations(next);}}
          canRework={()=>true} rework={target=>fixture.reworks.push(target)} dispatch={(change,preflight,preparationId)=>dispatch({key:'acceptChange',change,preflight,...(preparationId===undefined?{}:{preparationId})})}>
          <div className="fixture">{environment&&<aside aria-label="环境回归"><EnvironmentCheckList checks={environment} t={t}/></aside>}{mounted&&ids.map((id,index)=><section key={index} data-entry={index}><h2>{id} · Ready</h2>
            <ChangeLifecycleActions change={{id,projectId:project,revision}} t={t}
              runtime={changeRuntimeFixture({state:{stage:'ready',acceptance:{kind:'awaitingHuman'}},capabilities:{...changeRuntimeFixture({state:{stage:'done'}}).capabilities,accept:{status:'allowed'},rework:{status:'allowed'}}})}
              pendingOperation={operations[id]??null} deleting={false} draftRunnable={false} onRework={()=>{}} onDelete={()=>{}} onStart={()=>{}} onRecoverStartup={()=>{}} />{index===1&&externalFocus&&<input aria-label="外部焦点验证" style={{position:"fixed",right:8,bottom:8,width:120,zIndex:2001}} />}
          </section>)}</div>
        </AcceptInteractionProvider>;
        return observeNotifications ? <ErrorNotifications>{content}</ErrorNotifications> : content;
      }
      fixture.resolveCheck=(id,blockers=[],index=0,revision=1,basis='basis',operation='accept',basisChanges=null,facts={})=>{
        const request=fixture.pendingChecks.filter(x=>x.id===id&&!x.done)[index];
        if(!request)throw Error('missing query '+id);request.done=true;
        request.resolve(acceptPreflightFixture({projectId:'project',changeId:id,revision,eligible:!blockers.length,blockers,acceptanceBasis:basis,operation,basisChanges,...facts}));
      };
      fixture.resolveAll=()=>fixture.pendingChecks.filter(x=>!x.done).forEach(x=>{x.done=true;x.resolve(acceptPreflightFixture({projectId:'project',changeId:x.id,revision:1,eligible:true,blockers:[],acceptanceBasis:'basis',operation:'accept',basisChanges:null}));});
      fixture.rejectCheck=(id)=>{const r=fixture.pendingChecks.find(x=>x.id===id&&!x.done);if(!r)throw Error('missing query '+id);r.done=true;r.reject({code:30501,message:'qualification failed',errorId:'original-read'});};
      fixture.finishCommand=(fail=false)=>{const r=fixture.commands.find(x=>!x.done);if(!r)throw Error('missing command');r.done=true;if(fail)r.reject({code:90801,message:'result unconfirmed',errorId:'original-write'});else r.resolve({projectId:r.project,changeId:r.id,revision:r.revision,commandId:r.commandId,done:true,failed:false,failure:null,steps:[]});};
      createRoot(document.getElementById('root')!).render(<Fixture/>);
