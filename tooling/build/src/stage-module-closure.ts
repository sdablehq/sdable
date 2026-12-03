import { build, type Plugin } from 'esbuild';
import { cp, mkdir, readFile } from 'node:fs/promises';
import { dirname, extname, join, relative, resolve, sep } from 'node:path';

export interface ModuleRoot { source: string; destination: string }
export interface ModuleEntry { source: string; destination: string }
export interface ModuleClosureOptions {
  repositoryRoot: string;
  destination: string;
  entries: ModuleEntry[];
  moduleRoots: ModuleRoot[];
  externalPackages?: string[];
}

export async function stageModuleClosure(options: ModuleClosureOptions): Promise<string[]> {
  const { repositoryRoot, destination, entries, moduleRoots, externalPackages = [] } = options;
  const analyzed = await build({
    absWorkingDir: repositoryRoot, entryPoints: entries.map(entry => entry.source),
    outdir: join(destination, '.analysis'), write: false, bundle: true, metafile: true,
    platform: 'node', format: 'esm', target: 'node22', external: externalPackages,
  });
  const localInputs = Object.keys(analyzed.metafile!.inputs).map(path => resolve(repositoryRoot, path))
    .filter(path => !path.split(sep).includes('node_modules'));
  const outputs = new Map<string, string>();
  for (const source of localInputs) {
    const entry = entries.find(entry => resolve(entry.source) === source);
    const owner = moduleRoots.find(owner => source.startsWith(resolve(owner.source) + sep));
    if (!entry && !owner) throw new Error(`Runtime module has no product material owner: ${source}`);
    const output = entry?.destination ?? join(owner!.destination, relative(owner!.source, source).replace(/\.ts$/, '.mjs'));
    if ([...outputs.values()].includes(output)) throw new Error(`Runtime material collision: ${output}`);
    outputs.set(source, output);
  }
  for (const [source, output] of outputs) {
    const target = join(destination, output);
    await mkdir(dirname(target), { recursive: true });
    if (extname(source) === '.mjs') {
      await cp(source, target);
      continue;
    }
    const plugin: Plugin = {
      name: 'product-module-material',
      setup(context) {
        context.onResolve({ filter: /./ }, async args => {
          if (!args.importer || args.pluginData?.materialResolved || args.path.startsWith('node:')) return;
          const resolved = await context.resolve(args.path, {
            importer: args.importer, resolveDir: args.resolveDir, kind: args.kind,
            pluginData: { materialResolved: true },
          });
          const material = outputs.get(resolved.path);
          if (!material) return;
          let specifier = relative(dirname(output), material).split(sep).join('/');
          if (!specifier.startsWith('.')) specifier = './' + specifier;
          return { path: specifier, external: true };
        });
        context.onLoad({ filter: /\.ts$/ }, async args => {
          if (!outputs.has(args.path)) return;
          let contents = await readFile(args.path, 'utf8');
          contents = contents.replace(/new URL\((["'])(\.{1,2}\/[^"']+)\1,\s*import\.meta\.url\)/g,
            (expression, _quote: string, specifier: string) => {
              const child = outputs.get(resolve(dirname(args.path), specifier));
              if (!child) return expression;
              let emitted = relative(dirname(output), child).split(sep).join('/');
              if (!emitted.startsWith('.')) emitted = './' + emitted;
              return `new URL(${JSON.stringify(emitted)}, import.meta.url)`;
            });
          return { contents, loader: 'ts', resolveDir: dirname(args.path) };
        });
      },
    };
    await build({
      absWorkingDir: repositoryRoot, entryPoints: [source], outfile: target,
      bundle: true, platform: 'node', format: 'esm', target: 'node22',
      external: externalPackages, plugins: [plugin], legalComments: 'inline',
      banner: { js: "import { createRequire as __sdableCreateRequire } from 'node:module'; const require = __sdableCreateRequire(import.meta.url);" },
    });
  }
  return Object.keys(analyzed.metafile!.inputs).map(path => resolve(repositoryRoot, path));
}
