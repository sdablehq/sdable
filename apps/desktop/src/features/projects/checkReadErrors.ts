import { AppResponseError, retainHandlingError, type ApplicationCommandError } from "../../lib/errors";

export function combineCheckReadErrors(errors: readonly ApplicationCommandError[]): ApplicationCommandError | null {
  const faults = errors.filter((error): error is AppResponseError => error instanceof AppResponseError);
  const primary = faults[0];
  if (!primary) return errors[0] ?? null;
  for (const secondary of faults.slice(1)) retainHandlingError(primary, secondary);
  return primary;
}
