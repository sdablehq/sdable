import type { HistoryEvent, HistoryTimelineNode } from "../../../types/history";

export const settledEvent: HistoryEvent = {
  "applicability": "notApplicable",
  "changeId": "change:fc3dbbdc25c3",
  "data": {
    "kind": "actionSettled",
    "receipt": {
      "actionExecutionId": "implement-change-1794720500719295000",
      "attemptId": "attempt:browser-chain",
      "changeId": "change:fc3dbbdc25c3",
      "domain": "change",
      "errorCode": null,
      "failedStep": null,
      "kind": "implementChange",
      "projectId": "project:87346ea5f7b724a3a4bfb0c3427748f2898a83743ab9d67df1554f41abfdba88",
      "recoverable": false,
      "revision": 1,
      "sessionId": "session:599b3163bba8ec969a8e4d1163246a6a0ced842a46825a62cfe139c83d4dea4d",
      "status": "completed",
      "technicalDetailDigest": "sha256:824553751efa0337036b805930ced987f3a2cf6da6fbc9543fa743887f5165c8",
      "updatedAtMs": 1794720503289
    }
  },
  "eventId": "event:0bba68bb1dd920d474b94f85b489170d",
  "historyVersion": 1,
  "kind": "actionSettled",
  "occurredAtMs": 1794720503289,
  "projectId": "project:87346ea5f7b724a3a4bfb0c3427748f2898a83743ab9d67df1554f41abfdba88",
  "recordedAtMs": 1794720503290,
  "schemaVersion": 1,
  "sequence": 9,
  "source": {
    "executionId": "implement-change-1794720500719295000",
    "kind": "action",
    "revision": 1
  }
};

export const settledNode: HistoryTimelineNode = {
  "actor": {
    "kind": "agent",
    "sessionId": "session:599b3163bba8ec969a8e4d1163246a6a0ced842a46825a62cfe139c83d4dea4d"
  },
  "anchorEventId": "event:0bba68bb1dd920d474b94f85b489170d",
  "content": {
    "domain": "change",
    "executionId": "implement-change-1794720500719295000",
    "key": "implementChange",
    "kind": "action",
    "status": "completed",
    "supersedesExecutionId": null
  },
  "display": "main",
  "durationMs": 2570,
  "endAtMs": 1794720503289,
  "endRecorded": true,
  "firstSequence": 6,
  "fragment": false,
  "id": "action:implement-change-1794720500719295000:event:88302e9ed704f36ed5289938e42b3e48",
  "lane": "system",
  "memberCount": 4,
  "orderSequence": 6,
  "orderSlot": 1,
  "result": "succeeded",
  "stepCount": 2,
  "summaries": [],
  "summariesTruncated": false,
  "timeKind": "longRunning",
  "title": {
    "enUS": "Implement Change",
    "zhCN": "实施 Change"
  }
};
