import "@desktop/styles/appearance.scss";
import "@desktop/styles/app.scss";
import type { Locale } from "@desktop/i18n/locales";
import { actionExecutionFixture } from "../../../../fixtures/data/domain-data.ts";
declare const window: Window & { updateAppearance:(next:{locale?:Locale;theme?:string;size?:number;revision?:number})=>void; retries:number };
const image = `data:image/svg+xml,${encodeURIComponent('<svg xmlns="http://www.w3.org/2000/svg" width="240" height="120" viewBox="0 0 240 120"><rect width="240" height="120" fill="#0b817a"/><circle cx="60" cy="60" r="32" fill="#ffffff"/><path d="M110 85 145 25 180 85Z" fill="#f1cc4a"/></svg>')}`;

    import {useEffect,useState} from "react";
    import {createRoot} from "react-dom/client";
    import {ExecutionContent} from "@desktop/features/actions/ExecutionContent";
    import {DefinitionReview} from "@desktop/features/chat/DefinitionReview";
    import {EvidenceContent} from "@desktop/features/evidence/EvidenceContent";
    const longLine="LONG_REC009_".repeat(85);
    const longText=Array.from({length:45},(_,i)=>"Recorded output "+i+" "+longLine).join("\n");
    const docs={proposal:"## Why\n\n"+longText,design:"## Context\n\nDesign original",tasks:"## Tasks\n\n- Preserve output",specs:[{capability:"board",content:"### Requirement: Recorded\n\nSHALL remain readable"}]};
    const execution=actionExecutionFixture({id:"action-1",projectId:"p",changeId:"c",domain:"preview",kind:"startPreview",actor:{kind:"human"},title:"Start Preview",presentation:"dialog",status:"failed",startedAtMs:1000,updatedAtMs:4000,deadlineAtMs:10000,recoverable:false,outputs:[],revision:1,steps:[{key:"prepare",label:"Prepare",status:"completed",detail:"Prepared"},{key:"run",label:"Run service",status:"failed",dependsOn:["prepare"],detail:longText}]});
    function App(){
      const [locale,setLocale]=useState<Locale>("en-US");
      const [theme,setTheme]=useState("light");
      const [size,setSize]=useState(12);
      const [revision,setRevision]=useState(1);
      window.updateAppearance=(next)=>{if(next.locale)setLocale(next.locale);if(next.theme)setTheme(next.theme);if(next.size)setSize(next.size);if(next.revision)setRevision(next.revision)};
      useEffect(()=>{document.documentElement.dataset.theme=theme;document.documentElement.dataset.reducedMotion="true";document.documentElement.style.setProperty("--appearance-ui-size",size+"px");document.documentElement.style.setProperty("--appearance-code-size",size+"px")},[theme,size]);
      return <main className="appearance-fixture">
        <section aria-label="Execution content" className="appearance-fixture__panel"><ExecutionContent execution={{...execution,revision}} locale={locale}/></section>
        <section aria-label="Definition content" className="appearance-fixture__panel assistant-thread"><DefinitionReview review={{version:1,locale,description:"Recorded description",documents:docs}} locale={locale}/></section>
        <section aria-label="Evidence text" className="appearance-fixture__panel"><EvidenceContent kind="text" content={"# Evidence\n\n"+longText} locale={locale}/></section>
        <section aria-label="Evidence code" className="appearance-fixture__panel"><EvidenceContent kind="code" content={"const recorded = 1;\n"+longLine} locale={locale}/></section>
        <section aria-label="Evidence image" className="appearance-fixture__panel"><EvidenceContent kind="image" content={image} locale={locale} summary="Recorded image"/></section>
        <section aria-label="Evidence image error" className="appearance-fixture__panel"><EvidenceContent kind="image" content="/missing-evidence.png" locale={locale}/></section>
      </main>;
    }
    createRoot(document.getElementById("root")!).render(<App/>);
