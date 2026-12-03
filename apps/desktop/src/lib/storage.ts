import { invoke } from "./desktop";
import type { StorageFinding, RuntimeStorageInspection } from "../types/storage";

export const inspectRuntimeStorage = () => invoke<RuntimeStorageInspection>("inspect_runtime_storage");

export const inspectStorageStatus = () => invoke<StorageFinding[]>("inspect_storage_status");
