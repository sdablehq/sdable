import { render } from "vitest-browser-react/pure";
import { changeFixture } from "../../../../fixtures/data/domain-data.ts";
import type { ComponentProps } from "react";
import {useState} from "react";
import {DefinitionReview} from "@desktop/features/chat/DefinitionReview";
import {ChangeOpenSpec} from "@desktop/features/projects/ChangeOpenSpec";
import {ChangeDefinitionSpecsContent} from "@desktop/features/definition/ChangeDefinitionSpecsContent";
import {DefinitionDocumentContent,DefinitionSpecsContent} from "@desktop/features/definition/DefinitionDocumentContent";
import {locales} from "@desktop/i18n/locales";
declare const window: Window & { first: ComponentProps<typeof ChangeOpenSpec>["documents"]; updateCurrent:()=>void };
export function mountFixture(container: HTMLElement) {

const first={proposal:"## Why\n\nWHEN changed, MAYBE inspect original",design:"## Context\n\nFirst design",tasks:"## Tasks\n\nFirst task",specs:[{capability:"board",content:"## ADDED Requirements\n\n### Requirement: First rule\n\nSHALL remain"}]};
const second={...first,proposal:"## Why\n\nSecond current version",specs:[{capability:"board",content:"## MODIFIED Requirements\n\nSecond rule"}]};
window.first=first;
function App(){
      const [documents,setDocuments]=useState(first);
      window.updateCurrent=()=>setDocuments(second);
      const change=changeFixture({stage:"Draft",id:"c",projectId:"p",definitionDocuments:documents,specImpacts:[{key:"board/spec",title:"Board Specification",kind:"added"}],requirements:[{id:"req",changeId:"c",kind:"openSpec",spec:"board",operation:"added",content:"SHALL remain",scenarios:[],contentFingerprint:"fixture"}]});
      const t=locales["zh-CN"];
      return <main>
        <section aria-label="review"><DefinitionReview review={{version:1,locale:"zh-CN",description:"Original description",documents:first}} locale="zh-CN"/></section>
        <section aria-label="current"><ChangeOpenSpec documents={documents} locale="zh-CN" t={t} specs={<ChangeDefinitionSpecsContent change={change} locale="zh-CN" t={t}/>} /></section>
        <section aria-label="history"><DefinitionDocumentContent content={first.proposal} locale="zh-CN"/><DefinitionSpecsContent specs={first.specs} locale="zh-CN"/></section>
      </main>;
    }
return render(<App/>, { container });
}
