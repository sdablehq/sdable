export interface ChangedPath { status: string; before?: string; after?: string }

export function parseNameStatus(bytes: Buffer): ChangedPath[] {
  const tokens = bytes.toString().split("\0");
  const changes: ChangedPath[] = [];
  for (let index = 0; index < tokens.length && tokens[index];) {
    const status = tokens[index++]!;
    const before = tokens[index++]!;
    if (status.startsWith("R") || status.startsWith("C")) {
      changes.push({ status, before, after: tokens[index++]! });
    } else if (status === "D") {
      changes.push({ status, before });
    } else {
      changes.push({ status, after: before });
    }
  }
  return changes;
}
