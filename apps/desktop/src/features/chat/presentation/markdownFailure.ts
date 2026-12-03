import { ERROR_CODES } from "../../../lib/errorCatalog";
import type { AppResponse } from "../../../types/errors";
export function markdownFailure(cause: unknown, scenario: string): AppResponse {
  return {
    code: ERROR_CODES.internalCommandFailed,
    message: "Could not prepare message",
    data: {
      errorId: crypto.randomUUID(),
      module: "assistant-markdown",
      scenario,
      technicalDetail: cause instanceof Error ? cause.message : String(cause),
      stack: cause instanceof Error ? cause.stack : null,
    },
  };
}
