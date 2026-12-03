export type DiagnosticCode = number | string;
export type DiagnosticValue =
  | string
  | number
  | boolean
  | null
  | DiagnosticValue[]
  | {
      [k: string]: DiagnosticValue;
    };

export interface DiagnosticContract {
  envelope: DiagnosticEnvelope;
  loss: DiagnosticLoss;
  runtime: RuntimeErrorDiagnostic;
  source: DiagnosticSourceSnapshot;
  [k: string]: unknown;
}
export interface DiagnosticEnvelope {
  code: number;
  data: unknown;
  message: string;
  [k: string]: unknown;
}
export interface DiagnosticLoss {
  omittedCount?: number | null;
  path: string;
  reason: string;
  [k: string]: unknown;
}
export interface RuntimeErrorDiagnostic {
  causes?: RuntimeErrorDiagnostic[];
  code?: DiagnosticCode;
  data?: DiagnosticValue;
  diagnosticLosses?: DiagnosticLoss[];
  errorId?: string;
  handlingErrors?: RuntimeErrorDiagnostic[];
  message: string;
  name: string;
  stack?: string;
  [k: string]: unknown;
}
export interface DiagnosticSourceSnapshot {
  code?: number | null;
  context?: unknown;
  errorId?: string | null;
  ioKind?: string | null;
  message: string;
  name: string;
  rawOsError?: number | null;
  [k: string]: unknown;
}
