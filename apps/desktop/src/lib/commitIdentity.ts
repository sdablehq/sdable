const fullCommitPattern = /^(?:[0-9a-f]{40}|[0-9a-f]{64})$/i;
const allZeroPattern = /^0+$/;

/** Reading positions show the first 8 characters; actions keep the original value. */
export function shortCommit(commit: string): string {
  return commit.slice(0, 8);
}

/** Host-supported full commit identity: exactly 40 or 64 hex characters and not all zero. */
export function isFullCommitOid(value: string): boolean {
  return fullCommitPattern.test(value) && !allZeroPattern.test(value);
}
