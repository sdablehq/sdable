export const catalogStoragePolicy = Object.freeze({
  manifestLines: 1000,
  shardLines: Object.freeze({ definitions: 8000, coverage: 12000, basis: 8000, sets: 1000 }),
  aggregateBytes: 8 * 1024 * 1024,
});
