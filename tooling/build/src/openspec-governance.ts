import { createHash } from "node:crypto";
import {
  lstatSync,
  readFileSync,
  readdirSync,
  realpathSync,
  statSync,
} from "node:fs";
import { isAbsolute, join, relative, resolve } from "node:path";
import { fileURLToPath } from "node:url";

export const sdableSchemaName = "sdable-schema-v1";
export const sdableGovernanceModelName = "sdable-governance-model";

const formalSchemaSource = fileURLToPath(
  new URL(`../../../apps/desktop/resources/sdable-governance/${sdableSchemaName}`, import.meta.url),
);

export interface OpenSpecGovernanceAssetIdentity {
  schemaName: string;
  schemaVersion: number;
  schemaDigest: string;
  modelName: typeof sdableGovernanceModelName;
  modelVersion: number;
  modelDigest: string;
}

type AcceptedFile = {
  logicalPath: string;
  path: string;
};

export function inspectPackagedSdableGovernance(
  schemasRoot: string,
  expected = inspectSdableGovernanceAsset(formalSchemaSource),
): OpenSpecGovernanceAssetIdentity {
  const retired = readdirSync(schemasRoot).find(
    name => name.startsWith("sdable-schema-") && name !== sdableSchemaName,
  );
  if (retired) throw new Error(`Packaged OpenSpec contains a retired Sdable schema: ${retired}`);

  const identity = inspectSdableGovernanceAsset(join(schemasRoot, sdableSchemaName));
  if (identity.schemaDigest !== expected.schemaDigest || identity.modelDigest !== expected.modelDigest) {
    throw new Error(`Packaged ${sdableSchemaName} differs from the formal governance assets`);
  }
  return identity;
}

export function inspectSdableGovernanceAsset(
  schemaRoot: string,
): OpenSpecGovernanceAssetIdentity {
  const root = resolve(schemaRoot);
  const canonicalRoot = realpathSync(root);
  if (!statSync(canonicalRoot).isDirectory()) {
    throw new Error(`Sdable schema root is not a directory: ${root}`);
  }

  const schemaBytes = readContainedRootFile(
    canonicalRoot,
    root,
    "schema.yaml",
  );
  const schemaText = schemaBytes.toString("utf8");
  const schemaName = topLevelScalar(schemaText, "name");
  const schemaVersionText = topLevelScalar(schemaText, "version");
  if (!/^[1-9][0-9]*$/.test(schemaVersionText)) {
    throw new Error("Sdable schema version must be a positive integer");
  }
  const schemaVersion = Number(schemaVersionText);
  if (schemaName !== sdableSchemaName || schemaVersion !== 1) {
    throw new Error(
      `Expected ${sdableSchemaName} version 1, found ${schemaName} version ${schemaVersion}`,
    );
  }

  const modelBytes = readContainedRootFile(
    canonicalRoot,
    root,
    "governance-model.yaml",
  );
  const model = exactGovernanceModel(modelBytes, schemaName, schemaVersion);

  const templates = join(root, "templates");
  const canonicalTemplates = realpathSync(templates);
  if (
    !isWithin(canonicalRoot, canonicalTemplates) ||
    !statSync(canonicalTemplates).isDirectory()
  ) {
    throw new Error(`Sdable templates escape their schema root: ${templates}`);
  }
  const files: AcceptedFile[] = [
    { logicalPath: "schema.yaml", path: realpathSync(join(root, "schema.yaml")) },
  ];
  collectTemplateFiles(
    templates,
    canonicalTemplates,
    "",
    new Set(),
    files,
  );
  files.sort((left, right) =>
    Buffer.compare(
      Buffer.from(left.logicalPath, "utf8"),
      Buffer.from(right.logicalPath, "utf8"),
    ),
  );

  const digest = createHash("sha256").update(
    "sdable-openspec-schema-tree-v1\0",
  );
  for (const file of files) {
    const path = Buffer.from(file.logicalPath, "utf8");
    const contents = readFileSync(file.path);
    const pathLength = Buffer.alloc(8);
    const contentLength = Buffer.alloc(8);
    pathLength.writeBigUInt64BE(BigInt(path.length));
    contentLength.writeBigUInt64BE(BigInt(contents.length));
    digest.update(pathLength).update(path).update(contentLength).update(contents);
  }

  return {
    schemaName,
    schemaVersion,
    schemaDigest: `sha256:${digest.digest("hex")}`,
    modelName: sdableGovernanceModelName,
    modelVersion: model.version,
    modelDigest: `sha256:${createHash("sha256").update(modelBytes).digest("hex")}`,
  };
}

function collectTemplateFiles(
  displayDirectory: string,
  canonicalTemplates: string,
  relativeDirectory: string,
  activeDirectories: Set<string>,
  files: AcceptedFile[],
) {
  const canonicalDirectory = realpathSync(displayDirectory);
  if (!isWithin(canonicalTemplates, canonicalDirectory)) {
    throw new Error(`Sdable template directory escapes templates: ${displayDirectory}`);
  }
  if (activeDirectories.has(canonicalDirectory)) {
    throw new Error(`Sdable template directory cycle: ${displayDirectory}`);
  }
  activeDirectories.add(canonicalDirectory);
  try {
    for (const entry of readdirSync(displayDirectory, { withFileTypes: true })) {
      const displayPath = join(displayDirectory, entry.name);
      const logicalPath = relativeDirectory
        ? `${relativeDirectory}/${entry.name}`
        : entry.name;
      const canonicalPath = realpathSync(displayPath);
      if (!isWithin(canonicalTemplates, canonicalPath)) {
        throw new Error(`Sdable template entry escapes templates: ${displayPath}`);
      }
      const metadata = statSync(canonicalPath);
      if (metadata.isDirectory()) {
        collectTemplateFiles(
          displayPath,
          canonicalTemplates,
          logicalPath,
          activeDirectories,
          files,
        );
      } else if (metadata.isFile()) {
        files.push({
          logicalPath: `templates/${logicalPath}`,
          path: canonicalPath,
        });
      } else {
        throw new Error(`Unsupported Sdable template entry: ${displayPath}`);
      }
    }
  } finally {
    activeDirectories.delete(canonicalDirectory);
  }
}

function readContainedRootFile(
  canonicalRoot: string,
  root: string,
  name: string,
): Buffer {
  const logical = join(root, name);
  const metadata = lstatSync(logical);
  const canonical = realpathSync(logical);
  if (!isWithin(canonicalRoot, canonical) || !statSync(canonical).isFile()) {
    throw new Error(`Sdable schema file escapes its schema root: ${logical}`);
  }
  if (!metadata.isFile() && !metadata.isSymbolicLink()) {
    throw new Error(`Sdable schema file is not a file: ${logical}`);
  }
  return readFileSync(canonical);
}

function exactGovernanceModel(
  bytes: Buffer,
  schemaName: string,
  schemaVersion: number,
): { version: number } {
  const normalized = bytes.toString("utf8").replaceAll("\r\n", "\n").trimEnd();
  const expected = [
    `name: ${sdableGovernanceModelName}`,
    `version: ${schemaVersion}`,
    `compatibleSchema: ${schemaName}`,
  ].join("\n");
  if (normalized !== expected) {
    throw new Error(
      `Sdable governance model must contain exactly name, version and compatibleSchema: ${normalized}`,
    );
  }
  return { version: schemaVersion };
}

function topLevelScalar(text: string, key: string): string {
  const match = new RegExp(`^${key}:\\s*([^\\s#]+)\\s*$`, "m").exec(text);
  return match?.[1] ?? "";
}

function isWithin(root: string, target: string): boolean {
  const path = relative(root, target);
  return path === "" || (!path.startsWith("..") && !isAbsolute(path));
}
