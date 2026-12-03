export const presentationWorkMetrics = {
  timelineBuilds: 0,
  timelineReuses: 0,
  governanceBuilds: 0,
  governanceReuses: 0,
  placementBuilds: 0,
  placementReuses: 0,
  reconcileFull: 0,
  reconcileIncremental: 0,
  reconcileVisits: 0,
  conversions: 0,
  projectedOwners: [] as string[],
  selectedMessages: [] as string[],
  measuredMessages: [] as string[],
  executionPartVisits: 0,
  timelineEntriesCopied: 0,
  timelineSlotWrites: 0,
  presentationOwnerVisits: 0,
  presentationLookupVisits: 0,
  presentationRevisionChecks: 0,
  turnMetadataVisits: 0,
  materializedEventVisits: 0,
  materializedLookupVisits: 0,
  sdkInputSlotsRead: 0,
  displayIdentityVisits: 0,
  rowBuildVisits: 0,
  groupItemsCopied: 0,
  summaryScanItems: 0,
  messageRenders: 0,
  messageRenderIds: [] as string[],
  activityItemRenders: 0,
  mountedMessages: 0,
  mountedActivityItems: 0,
  batchReceived: 0,
  batchFolded: 0,
  batchPublished: 0,
};

export function resetPresentationWorkMetrics(): void {
  presentationWorkMetrics.timelineBuilds = 0;
  presentationWorkMetrics.timelineReuses = 0;
  presentationWorkMetrics.governanceBuilds = 0;
  presentationWorkMetrics.governanceReuses = 0;
  presentationWorkMetrics.placementBuilds = 0;
  presentationWorkMetrics.placementReuses = 0;
  presentationWorkMetrics.reconcileFull = 0;
  presentationWorkMetrics.reconcileIncremental = 0;
  presentationWorkMetrics.reconcileVisits = 0;
  presentationWorkMetrics.conversions = 0;
  presentationWorkMetrics.projectedOwners.length = 0;
  presentationWorkMetrics.selectedMessages.length = 0;
  presentationWorkMetrics.measuredMessages.length = 0;
  presentationWorkMetrics.executionPartVisits = 0;
  presentationWorkMetrics.timelineEntriesCopied = 0;
  presentationWorkMetrics.timelineSlotWrites = 0;
  presentationWorkMetrics.presentationOwnerVisits = 0;
  presentationWorkMetrics.presentationLookupVisits = 0;
  presentationWorkMetrics.presentationRevisionChecks = 0;
  presentationWorkMetrics.turnMetadataVisits = 0;
  presentationWorkMetrics.materializedEventVisits = 0;
  presentationWorkMetrics.materializedLookupVisits = 0;
  presentationWorkMetrics.sdkInputSlotsRead = 0;
  presentationWorkMetrics.displayIdentityVisits = 0;
  presentationWorkMetrics.rowBuildVisits = 0;
  presentationWorkMetrics.groupItemsCopied = 0;
  presentationWorkMetrics.summaryScanItems = 0;
  presentationWorkMetrics.messageRenders = 0;
  presentationWorkMetrics.messageRenderIds.length = 0;
  presentationWorkMetrics.activityItemRenders = 0;
  presentationWorkMetrics.batchReceived = 0;
  presentationWorkMetrics.batchFolded = 0;
  presentationWorkMetrics.batchPublished = 0;
}

export function presentationLookup<K, V>(map: ReadonlyMap<K, V>, key: K): V | undefined {
  presentationWorkMetrics.presentationLookupVisits += 1;
  return map.get(key);
}
