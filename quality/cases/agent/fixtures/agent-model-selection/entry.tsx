import { render } from "vitest-browser-react/pure";
import type {AgentModelSelectionValue} from "@desktop/components/agent/AgentModelSelection";
import type {AgentModelOption} from "@desktop/types/session";
import {useEffect, useState} from "react";
import {AgentModelSelection} from "@desktop/components/agent/AgentModelSelection";
declare const window: Window & {selections: AgentModelSelectionValue[]; modelEvents: { opened: number; chosen: string[] }};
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
      ] : agent === "cursor" ? [
        {...base,id:"grok-4.7",name:"Grok 4.7",supportedReasoningEfforts:["low","medium","high","xhigh"],defaultReasoningEffort:"high",supportedServiceTiers:["fast"],defaultServiceTier:"fast"},
        {...base,id:"deepseek-v41-flash-1017",name:"DeepSeek V4.1 Flash 1017",supportedReasoningEfforts:["none","low","medium","high","max"],defaultReasoningEffort:"high",supportedServiceTiers:[],defaultServiceTier:null},
        {...base,id:"composer-2.5",name:"Composer 2.5",supportedReasoningEfforts:[],defaultReasoningEffort:null,supportedServiceTiers:["fast"],defaultServiceTier:"fast"},
      ] : [
        {...base,id:"gpt-6",name:"GPT-6"},
        {...base,id:"gpt-5.6-luna",name:"Luna"},
        ...Array.from({length: Math.max(0, modelCount - 2)}, (_, index) => ({...base,id:`model-${index + 3}`,name:`Model ${index + 3}`})),
      ];
window.selections = [];
const onDemand = parameters.get("onDemand") === "1";
const emptyModels = parameters.get("models") === "0";
const arrive = parameters.get("arrive") === "1";
const readOnly = parameters.get("readOnly") === "1";
window.modelEvents = { opened: 0, chosen: [] };
function Harness() {
        const [arrived,setArrived] = useState(!arrive);
        const [selection,setSelection] = useState<AgentModelSelectionValue>(arrive ? {model:"deepseek-v41-flash-1017",reasoningEffort:null,serviceTier:null} : agent === "cursor" ? {model:"grok-4.7",reasoningEffort:"high",serviceTier:"fast"} : {model:agent === "opencode" ? "alpha/shared" : "gpt-6",reasoningEffort:"low",serviceTier:null});
        useEffect(() => {
          if (!arrive) return;
          const timer = setTimeout(() => setArrived(true), 20);
          return () => clearTimeout(timer);
        }, []);
        const pendingModels = models.map(model => ({...model,supportedReasoningEfforts:[],defaultReasoningEffort:null,supportedServiceTiers:[],defaultServiceTier:null}));
        return <><button>Outside</button><div style={{marginTop:300,marginLeft:300}}>
          <AgentModelSelection variant="composer"
            models={emptyModels && onDemand ? undefined : arrive && !arrived ? pendingModels : models}
            onDemand={onDemand} readOnly={readOnly}
            onOpen={() => { window.modelEvents.opened += 1; }}
            onChooseModel={modelName => { window.modelEvents.chosen.push(modelName); }}
            {...selection} modelLabel="Model" reasoningEffortLabel="Reasoning" speedLabel="Speed"
            standardSpeedLabel="Standard" fastSpeedLabel="Fast"
            onChange={next => {window.selections.push(next);setSelection(next);}} />
        </div></>;
      }
return render(<Harness/>, { container });
}
