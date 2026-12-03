import "@desktop/styles/app.scss";
import type {AgentInitializationState} from "@desktop/types/session";
import {mockIPC} from "@tauri-apps/api/mocks";
import { sessionRealtimeSnapshot } from "../../../../fixtures/data/session-realtime";
import {ipcArguments,stringArgument} from "../../../../fixtures/tauri/browser-ipc";
import {fixture} from "./state";
import {errorReporter} from "@desktop/lib/errorReporting";
import {errorPresentation} from "@desktop/lib/errors";

    import {createRoot} from "react-dom/client";
    import {ProjectEntry} from "@desktop/features/projects/ProjectEntry";
    fixture.calls=[];fixture.configured=0;fixture.globalReports=[];
    errorReporter.subscribe(report => fixture.globalReports.push({
      errorId:errorPresentation(report.error, report.fallback, report.locale).errorId, severity:report.severity,
    }));
    mockIPC(async(command,payload)=>{const args=ipcArguments(payload);
      fixture.calls.push({command,args:payload});
      if(command==="refresh_agent_models") {
        fixture.setStates({...fixture.catalog.initializationStates,[stringArgument(args,"adapter")]:"initializing"});
        return new Promise<void>((resolve,reject)=>{
          fixture.finish=()=>{fixture.setStates({...fixture.catalog.initializationStates,[stringArgument(args,"adapter")]:"ready"});resolve();};
          fixture.fail=()=>{const states:Record<string,AgentInitializationState>={...fixture.catalog.initializationStates,[stringArgument(args,"adapter")]:"failed"};fixture.catalog={...fixture.catalog,initializationStates:states};fixture.setStates(states);reject(fixture.catalog.modelDiscoveryDiagnostics?.[stringArgument(args,"adapter")]);};
        });
      }
      if(command==="get_agent_catalog")return fixture.catalog;
      if(command==="query_changes")return {items:[],nextCursor:null,matchedCount:0,totalCount:0,version:"fixture"};
      if(command==="get_agent_permission_attention")return [];
      if(command==="read_session_realtime_snapshot")return sessionRealtimeSnapshot({ epoch: "fixture",sessionId:"s",interactions:[]});
      if(command==="list_session_messages")return {paused:false,error:null,messages:[]};
      if(command==="list_evidence_reviews")return {revision:1,reviews:[],nextCursor:null};
      if(command==="cancel_agent_turn")return;
      if(command==="start_and_send_agent_message")return new Promise(()=>{});
      throw Error("Unexpected command: "+command);
    }, { shouldMockEvents: true });
    createRoot(document.getElementById("root")!).render(<ProjectEntry selectedProject={{id:"project-a",name:"Project A",sourcePath:"/fixture/project-a",sdablePath:"/fixture/project-a/.sdable",managementPath:"/fixture/project-a/.sdable",gitStatus:"existing",available:true}} onProjectSelected={()=>{}}/>);
