import type { StorageCompatibilityManifest, StorageFormatManifest } from "@sdable/build-tools/storage-compatibility";
import { required } from "../../fixtures/assertions.ts";
type ManifestFixture = Omit<StorageCompatibilityManifest, "formats"> & { formats: [StorageFormatManifest] };
import {test} from "vitest";
import assert from "node:assert/strict";
import {normalizeManifest, validateCompatibilityManifest} from "@sdable/build-tools/storage-compatibility";
const fixture="fixture.json";
const checksum="sha256:"+"a".repeat(64);
const source=(): ManifestFixture =>({manifestVersion:1,formats:[{kind:"app.fixture",scope:"application",currentDataVersion:1,supportedSources:["raw"],steps:[{id:"raw-to-1",from:"raw",to:1,checksum}],sourceFixture:fixture,fixtureProvenance:"sanitized baseline"}]});
const validate = (manifest: StorageCompatibilityManifest, prior?: StorageCompatibilityManifest | null) =>
 validateCompatibilityManifest(manifest, prior);
test("unchanged formats survive a release and a new version must cover the prior version",()=>{
 const old=source();validate(source(),old);
 const next=source();next.formats[0].currentDataVersion=2;
 assert.throws(()=>validate(next,old),/Missing or ambiguous/);
 next.formats[0].steps.push({id:"1-to-2",from:1,to:2,checksum});
 assert.throws(()=>validate(next,old),/published current/);
 next.formats[0].supportedSources.push(1);validate(next,old);
});
test("the old v2 envelope is rejected for the current and prior manifests",()=>{
 const old={...source(),manifestVersion:2};
 assert.throws(()=>validate(source(),old),/Unsupported prior compatibility manifest/);
 assert.throws(()=>validate(old),/Unsupported compatibility manifest/);
});
test("published contracts remain stable while source audit values do not gate delivery",()=>{
 const old=source(), changed=source();required(changed.formats[0].steps[0]).checksum="sha256:"+"b".repeat(64);
 validate(changed,old);
 required(changed.formats[0].steps[0]).checksum=""; validate(changed,old);
 required(changed.formats[0].steps[0]).id="different-contract";
 assert.throws(()=>validate(changed,old),/Published migration changed/);
 const missing=source();missing.formats[0].steps=[];assert.throws(()=>validate(missing,old),/Missing or ambiguous/);
});
test("ambiguous migration chains block a support claim",()=>{
 const ambiguous=source();ambiguous.formats[0].steps.push({...required(ambiguous.formats[0].steps[0]),id:"duplicate-source"});
 assert.throws(()=>validate(ambiguous),/ambiguous/);
});

test("retired file protocols retain their removal contract without freezing source audit", { timeout: 30_000 }, () => {
 const manifest = source();
 manifest.retirements = [{
   kind: "retired.fixture", scope: "runtime.root", supportedSources: ["unversioned"],
   steps: [{id: "retire-fixture", from: "unversioned", to: "removed", checksum}],
   sourceFixture: fixture, fixtureProvenance: "sanitized retired source",
 }];
 validate(manifest, structuredClone(manifest));
 const changed = structuredClone(manifest);
 const changedStep = required(required(required(changed.retirements)[0]).steps[0]);
 changedStep.checksum = "c".repeat(64);
 validate(changed, manifest);
 changedStep.id="different-retirement";
 assert.throws(() => validate(changed, manifest), /Published retirement changed/);
 const missing = structuredClone(manifest); missing.retirements = [];
 assert.throws(() => validate(missing, manifest), /Published retirement changed/);
});

test("historical identities are retained without making current execution ambiguous", { timeout: 30_000 }, () => {
 const old=source(), next=source();
 next.formats[0].currentDataVersion=2;
 next.formats[0].historicalSteps=next.formats[0].steps;
 next.formats[0].steps=[
  {id:"raw-to-2",from:"raw",to:2,checksum},
  {id:"1-to-2",from:1,to:2,checksum},
 ];
 next.formats[0].supportedSources.push(1);
 validate(next,old);
 validate(structuredClone(next),next);
 const changed=structuredClone(next);
 const changedHistorical = required(required(changed.formats[0].historicalSteps)[0]);
 changedHistorical.checksum="b".repeat(64);
 validate(changed,old);
 changedHistorical.to=3;
 assert.throws(()=>validate(changed,old),/Published migration changed/);
 const missing=structuredClone(next);
 missing.formats[0].historicalSteps=[];
 assert.throws(()=>validate(missing,next),/Published migration changed/);
 const noExecutor=structuredClone(next);
 noExecutor.formats[0].steps.shift();
 assert.throws(()=>validate(noExecutor,old),/Missing or ambiguous/);
 const duplicate=structuredClone(next);
 duplicate.formats[0].steps.push(required(required(duplicate.formats[0].historicalSteps)[0]));
 assert.throws(()=>validate(duplicate,old),/Duplicate/);
});

test("formal v1 absorbs published object contracts into explicitly supported database sources", () => {
 const old = source();
 const manifest: StorageCompatibilityManifest = {manifestVersion: 1, formats: [{
  ...old.formats[0], kind: "app.database", currentDataVersion: 2, supportedSources: [1],
  steps: [{id: "database-1-to-2", from: 1, to: 2, checksum}],
 }], absorbedFormats: [{
  kind: "app.fixture", scope: "application", historicalCurrentDataVersion: 1,
  supportedSources: ["raw", 1], historicalSteps: old.formats[0].steps,
  databaseKind: "app.database", databaseSources: [1], sourceFixture: fixture, fixtureProvenance: "sanitized baseline",
 }]};
 validate(manifest, old);
 validate(structuredClone(manifest), manifest);
 const change = (mutate: (value: StorageCompatibilityManifest) => void, pattern: RegExp) => {
  const changed = structuredClone(manifest); mutate(changed); assert.throws(() => validate(changed, old), pattern);
 };
 change(value => { value.manifestVersion = 2; }, /Unsupported compatibility manifest/);
 change(value => { required(value.absorbedFormats)[0]!.databaseSources = [2]; }, /database source is not supported/);
 change(value => { required(value.absorbedFormats)[0]!.databaseKind = "app.fixture"; }, /current database target/);
 change(value => { required(value.absorbedFormats)[0]!.scope = "project"; }, /owner differs/);
 change(value => { required(value.absorbedFormats)[0]!.supportedSources = ["raw"]; }, /published current source/);
 change(value => { required(value.absorbedFormats)[0]!.historicalSteps = []; }, /historical source path/);
 change(value => { required(value.absorbedFormats)[0]!.historicalSteps[0]!.id = "changed"; }, /Published migration changed/);
 change(value => { value.formats.push({...old.formats[0]}); }, /Duplicate absorbed/);
 for (const obsolete of [{currentDataVersion: 1}, {steps: old.formats[0].steps}, {...old.formats[0]}]) {
  change(value => { Object.assign(required(value.absorbedFormats)[0]!, obsolete); }, /must not retain a current object chain/);
 }
 const audit = structuredClone(manifest); required(audit.absorbedFormats)[0]!.historicalSteps[0]!.checksum = "changed";
 validate(audit, manifest);
 const drift = structuredClone(manifest); required(drift.absorbedFormats)[0]!.historicalCurrentDataVersion = 2;
 required(drift.absorbedFormats)[0]!.historicalSteps.push({id:"historical-1-to-2",from:1,to:2,checksum});
 assert.throws(() => validate(drift, manifest), /historical target changed/);
 const disappeared = structuredClone(manifest); disappeared.absorbedFormats = [];
 assert.throws(() => validate(disappeared, manifest), /absorbed format disappeared/);
});

test("absorbed history permits frozen branches but rejects cycles and disconnected sources", () => {
 const manifest: StorageCompatibilityManifest = {manifestVersion: 1, formats: [{...source().formats[0], kind:"app.database"}], absorbedFormats: [{
  kind:"app.object",scope:"application",historicalCurrentDataVersion:2,supportedSources:["split",1,2],
  historicalSteps:[{id:"split-to-1",from:"split",to:1,checksum},{id:"split-to-2",from:"split",to:2,checksum},{id:"historical-1-to-2",from:1,to:2,checksum}],
  databaseKind:"app.database",databaseSources:["raw"],sourceFixture:fixture,fixtureProvenance:"frozen split source",
 }]};
 validate(manifest);
 const cycle = structuredClone(manifest); required(cycle.absorbedFormats)[0]!.historicalSteps.push({id:"cycle",from:2,to:1,checksum});
 assert.throws(() => validate(cycle), /Cyclic absorbed/);
 const missing = structuredClone(manifest); required(missing.absorbedFormats)[0]!.supportedSources.push("unknown");
 assert.throws(() => validate(missing), /historical source path/);
 assert.throws(() => validate({...manifest,manifestVersion:3}), /Unsupported/);
});


test("normalization requires the same formal v1 envelope and prefixes absorbed fixtures", () => {
 const absorbed = {kind:"object",scope:"project",historicalCurrentDataVersion:1,supportedSources:[1],historicalSteps:[],databaseKind:"database",databaseSources:[1],sourceFixture:"fixture.json",sourceFixtures:["fixture.json"],fixtureProvenance:"source"};
 const manifest = normalizeManifest({manifestVersion:1,application:[],absorbedFormats:[{...absorbed,kind:"app.object"}],core:{manifestVersion:1,formats:[],absorbedFormats:[{...absorbed,kind:"core.object"}]}}, {manifestVersion:1,formats:[]});
 assert.equal(manifest.manifestVersion,1);
 assert.equal(required(manifest.absorbedFormats)[0]!.sourceFixture,"fixture.json");
 assert.deepEqual(required(manifest.absorbedFormats)[1]!.sourceFixtures,["crates/sdable-core/src/fixture.json"]);
 const runtime = normalizeManifest({manifestVersion:1,application:[],core:{manifestVersion:1,formats:[]}}, {manifestVersion:1,formats:[],absorbedFormats:[absorbed]});
 assert.equal(required(runtime.absorbedFormats)[0]!.sourceFixture,"runtime/fixture.json");
 assert.throws(() => normalizeManifest({manifestVersion:2,application:[],core:{manifestVersion:2,formats:[]}}, {manifestVersion:2,formats:[]}), /Unsupported compatibility manifest/);
 assert.throws(() => normalizeManifest({manifestVersion:1,application:[],core:{manifestVersion:1,formats:[]}}, {manifestVersion:2,formats:[]}), /Mismatched compatibility manifest versions/);
 assert.throws(() => normalizeManifest({manifestVersion:1,application:[],core:{manifestVersion:2,formats:[]}}, {manifestVersion:1,formats:[]}), /Mismatched compatibility manifest versions/);
});
