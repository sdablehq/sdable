import { render } from "vitest-browser-react/pure";
import type {AgentModelSelectionValue} from "@desktop/components/agent/AgentModelSelection";
import type {AgentModelOption} from "@desktop/types/session";
import {useState} from "react";
import {AgentModelSelection} from "@desktop/components/agent/AgentModelSelection";
declare const window: Window & {selections: AgentModelSelectionValue[]};
export function mountFixture(container: HTMLElement, search: string) {

const base: Omit<AgentModelOption,"id" | "name"> = {description:null,isDefault:false,inputModalities: ["text"], imageInput: { accepted: false, reason: null },supportedReasoningEfforts:["low","max"],defaultReasoningEffort:"low",supportedServiceTiers:["fast"],defaultServiceTier:null};
const parameters = new URLSearchParams(search);
const agent = parameters.get("agent") ?? undefined;
const modelCount = Math.max(2, Number(parameters.get("models") ?? 2) || 2);
const models: AgentModelOption[] = agent === "opencode" ? [
        {...base,id:"alpha/shared",name:"Shared",providerId:"alpha"},
        {...base,id:"beta/shared",name:"Shared",providerId:"beta"},
        {...base,id:"gamma/only",name:"Only source",providerId:"gamma"},
        {...base,id:"very-long-provider-identifier-for-a-narrow-window/a-model-name-that-also-runs-long",name:"A model name that also runs long",providerId:"very-long-provider-identifier-for-a-narrow-window"},
        {...base,id:"unscoped-model",name:"Unscoped"},
      ] : [
        {...base,id:"gpt-6",name:"GPT-6"},
        {...base,id:"gpt-5.6-luna",name:"Luna"},
        ...Array.from({length: Math.max(0, modelCount - 2)}, (_, index) => ({...base,id:`model-${index + 3}`,name:`Model ${index + 3}`})),
      ];
window.selections = [];
function Harness() {
        const [selection,setSelection] = useState<AgentModelSelectionValue>({model:agent === "opencode" ? "alpha/shared" : "gpt-6",reasoningEffort:"low",serviceTier:null});
        return <><button>Outside</button><div style={{marginTop:300,marginLeft:300}}>
          <AgentModelSelection variant="composer"
            models={models}
            {...selection} modelLabel="Model" reasoningEffortLabel="Reasoning" speedLabel="Speed"
            standardSpeedLabel="Standard" fastSpeedLabel="Fast"
            onChange={next => {window.selections.push(next);setSelection(next);}} />
        </div></>;
      }
return render(<Harness/>, { container });
}
