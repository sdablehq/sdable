import {mockIPC} from "@tauri-apps/api/mocks";
import type {PrincipleRecord} from "@desktop/types/semantics";
import type {ChangeStage} from "@desktop/types/change";
import {changeFixture} from "../../../../fixtures/data/domain-data";
import {useState} from 'react';
import {ChangeContextChoices} from '@desktop/features/projects/ChangeContextChoices';
import {ChangePrincipleChoices} from '@desktop/features/projects/ChangePrincipleChoices';
import {LineNumberedTextarea} from '@desktop/components/ui/LineNumberedTextarea';
import {locales} from '@desktop/i18n/locales';

export function createFixture() {
const principles: PrincipleRecord[]=[{content:'',scope:{kind:'global'},revision:1,key:'base',title:'Base rule',application:'base'},{content:'',scope:{kind:'global'},revision:1,key:'opt',title:'Optional rule',application:'optional'},{content:'',scope:{kind:'global'},revision:1,key:'later',title:'Later base',application:'base'}];
mockIPC(async command=>{
      if(command==='query_changes') {const stages:ChangeStage[]=['Draft','Running','Ready','Done'];return {items:stages.map(stage=>({change:changeFixture({id:stage,projectId:'fixture',title:stage,stage})})),nextCursor:null,matchedCount:4,totalCount:4,version:'fixture:1'};}
      if(command==='get_projection_invalidation_revision')return 1;
      return null;
    },{shouldMockEvents:true});
function App(){const [keys,setKeys]=useState<string[]>([]);const [text,setText]=useState(Array.from({length:60},(_,i)=>'Line '+i).join('\n'));return <>
      <ChangeContextChoices projectId='fixture' t={locales['en-US']} ownerId='Draft' selectedIds={[]} emptyLabel='Empty' onChange={()=>{}}/>
      <section id='editable' className='detail-section detail-principles'><ChangePrincipleChoices principles={principles} selectedKeys={keys} t={locales['en-US']} onChange={setKeys}/><output>{keys.join(',')}</output></section>
      <section id='readonly' className='detail-section detail-principles'><ChangePrincipleChoices principles={principles} selectedKeys={[]} effectiveKeys={['base','opt','missing']} t={locales['en-US']}/></section>
      <section id='saving' className='detail-section detail-principles'><ChangePrincipleChoices principles={principles} selectedKeys={[]} disabled t={locales['en-US']} onChange={setKeys}/></section>
      <div className='draft-description-field__editor'><LineNumberedTextarea aria-label='Description' value={text} onChange={setText} rows={8}/></div>
    </>}
;
return <App />;
}
