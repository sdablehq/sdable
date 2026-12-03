import type { DiagnosticEnvelope } from "@sdable/node-operations/diagnostic-contract.generated";
export interface AppResponse<T = unknown> extends Pick<DiagnosticEnvelope, "code" | "message"> {
  code: number;
  data: T | null;
  message: string;
}
