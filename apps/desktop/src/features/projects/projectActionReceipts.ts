import type { ProjectStore } from "../../state/project/projectStore";
import type { ProjectOperations } from "../../state/project/operationData";
export type ProjectActionReceipt = ProjectOperations["receipts"][string];
export function publishProjectReceipt(scope: ProjectStore, identity: string, receipt: ProjectActionReceipt) {
  scope.store.setState(data => ({ operations: { ...data.operations, receipts: { ...data.operations.receipts, [identity]: receipt } } }));
}
