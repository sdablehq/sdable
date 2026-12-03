export const historyWorkMetrics = { slotsRead: 0, slotsCopied: 0, indexVisits: 0 };
export function resetHistoryWorkMetrics() {
  historyWorkMetrics.slotsRead = 0;
  historyWorkMetrics.slotsCopied = 0;
  historyWorkMetrics.indexVisits = 0;
}
