export interface Output {
  schemaVersion: 1;
  updates: {
    scenarioId: string;
    disposition: "create" | "replace" | "remove" | "unresolved";
    summary: string;
    reason: string;
    testSource: string;
  }[];
}
