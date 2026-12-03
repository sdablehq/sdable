export type StartupDiagnostic = {
  id: string;
  code: number;
  scenario: string;
  component: string;
  summary: string;
  technicalDetail: string;
  data?: unknown;
};
