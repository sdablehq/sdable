import assert from "node:assert/strict";
import { test, vi } from "vitest";
import { ChangeQueryRequests } from "../../../apps/desktop/src/actions/changeQueryRequests.ts";
import type { ChangeQueryPage } from "../../../apps/desktop/src/types/changeQuery.ts";
import { required } from "../../fixtures/assertions.ts";

test("in-flight reads coalesce by full query and observation without retaining completed history", async () => {
  const pending: ((value:ChangeQueryPage)=>void)[]=[]; let calls=0;
  const requests=new ChangeQueryRequests(()=>{ calls++; return new Promise(resolve=>pending.push(resolve)); });
  const q={limit:50,stage:"Done" as const,stageEnteredFromMs:100};
  const a=requests.read("p",q,1); assert.equal(requests.read("p",{...q},1),a);
  const b=requests.read("p",{...q,search:"needle"},1); assert.notEqual(a,b);
  await vi.waitUntil(() => calls === 2); assert.equal(calls,2);
  const empty={items:[],nextCursor:null,matchedCount:0,totalCount:0,version:"1"};
  pending.forEach(resolve=>resolve(empty)); await Promise.all([a,b]);
  const c=requests.read("p",q,1); await vi.waitUntil(() => calls === 3); assert.equal(calls,3); required(pending[2])(empty); await c;
});

test("failed queries can retry without poisoning the range", async () => {
  let fail=true; let calls=0;
  const requests=new ChangeQueryRequests(async()=>{calls++;if(fail)throw new Error("offline");return {items:[],nextCursor:null,matchedCount:0,totalCount:0,version:"2"};});
  await assert.rejects(requests.read("p",{limit:50},1),/offline/);fail=false;
  assert.equal((await requests.read("p",{limit:50},1)).version,"2");assert.equal(calls,2);
});
