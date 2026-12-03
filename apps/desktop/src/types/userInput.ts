export type UserInputQuestion = {
  id: string;
  header: string;
  question: string;
  options: Array<{ label: string; description?: string }>;
};
export type UserInputRequest = {
  requestId: string;
  sessionId: string;
  turnId: string;
  questions: UserInputQuestion[];
};
export type UserInputResponse = {
  answers: Record<string, { answers: string[] }>;
  cancelled: boolean;
};
