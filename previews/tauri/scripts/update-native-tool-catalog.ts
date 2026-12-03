import {spawnSync} from 'node:child_process';
import {readFileSync,writeFileSync} from 'node:fs';
const path = new URL('../../../packages/preview-contracts/src/native-tools.json', import.meta.url);
const driver = new URL('../.runtime/stage/preview-tauri/cua-driver',import.meta.url).pathname;
function isRecord(value: unknown): value is Record<string, unknown> {
  return value !== null && typeof value === 'object' && !Array.isArray(value);
}
const distribution: unknown = JSON.parse(readFileSync(new URL('../third-party/cua/distribution.json',import.meta.url),'utf8'));
if (!isRecord(distribution) || typeof distribution.version !== 'string') throw new Error('Invalid Cua distribution pin');
const expected = distribution.version;
const version=spawnSync(driver,['--version'],{encoding:'utf8'});
if(version.status!==0 || !version.stdout.includes(expected))throw new Error('Cua driver version does not match distribution pin');
const catalog: unknown = JSON.parse(readFileSync(path,'utf8'));
if (!Array.isArray(catalog) || catalog.some(item => !isRecord(item) || typeof item.name !== 'string')) {
  throw new Error('Invalid native Cua catalog');
}
const generated = catalog.map(item => {
  if (!isRecord(item) || typeof item.name !== 'string') throw new Error('Invalid native Cua tool');
  const name = item.name;
  const result=spawnSync(driver,['describe',name],{encoding:'utf8'});
  if(result.status!==0)throw new Error(result.stderr || 'Cua schema extraction failed');
  const detail = result.stdout.split('description:\n')[1];
  if (!detail) throw new Error('Cua schema description is missing');
  const separator = '\ninput_schema:\n';
  const splitAt = detail.indexOf(separator);
  if (splitAt < 0) throw new Error('Cua input schema is missing');
  const description = detail.slice(0, splitAt);
  const schema = detail.slice(splitAt + separator.length);
  return {name,description:description.trim(),inputSchema:JSON.parse(schema) as unknown};
});
const text=JSON.stringify(generated,null,2)+'\n';
if(process.argv.includes('--write'))writeFileSync(path,text);
else if(readFileSync(path,'utf8')!==text)throw new Error('Native Cua catalog drift; inspect pinned version before regenerating');
