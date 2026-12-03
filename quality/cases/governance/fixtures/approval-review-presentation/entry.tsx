import { render } from "vitest-browser-react/pure";
import {useState} from "react";
import {ActivityItem} from "@desktop/features/chat/AssistantActivity";
import {locales} from "@desktop/i18n/locales";

export function mountFixture(container: HTMLElement) {
function App(){const [status,setStatus]=useState("denied");const item: React.ComponentProps<typeof ActivityItem>["item"]={current:false,activityKind:"approvalReview",id:"guardian_assessment:review-1",kind:"toolCall",text:null,toolName:"Guardian Review",toolData:null,parentToolName:null,arguments:JSON.stringify({reviewId:"review-1",targetItemId:"cmd-1",action:{type:"shell",command:"curl example.test"},review:{status:"inProgress"}}),result:JSON.stringify({reviewId:"review-1",targetItemId:"cmd-1",review:{status,rationale:status==="denied"?"Network access was denied":undefined}}),status:"complete"};return <><button onClick={()=>setStatus("timedOut")}>Timeout fixture</button><button onClick={()=>setStatus("aborted")}>Abort fixture</button><ActivityItem item={item} copy={locales["en-US"]}/></>}
;
return render(<App/>, { container });
}
