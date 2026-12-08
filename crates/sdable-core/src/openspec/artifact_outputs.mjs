import { realpathSync } from 'node:fs';
import path from 'node:path';
import { pathToFileURL } from 'node:url';

const [, cli, changeDir, patterns] = process.argv;
const packageRoot = path.dirname(path.dirname(realpathSync(cli)));
const resolver = path.join(packageRoot, 'dist/core/artifact-graph/outputs.js');
const { resolveArtifactOutputs } = await import(pathToFileURL(resolver));
const root = realpathSync(changeDir);
const outputs = JSON.parse(patterns).map((pattern) =>
  resolveArtifactOutputs(root, pattern).map((file) => path.relative(root, file).split(path.sep).join('/')),
);
process.stdout.write(JSON.stringify(outputs));
