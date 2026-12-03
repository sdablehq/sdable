import type { AttemptServiceBinding } from "../types/runtime";

export function selectPreviewService(
  bindings: AttemptServiceBinding[],
  attemptId: string | null,
  selectedServiceId: string | null,
): AttemptServiceBinding | null {
  if (!attemptId) return null;
  const candidates = bindings.filter((binding) => binding.attemptId === attemptId);
  if (selectedServiceId) {
    return candidates.find((binding) => binding.serviceId === selectedServiceId && binding.preview) ?? null;
  }
  const previews = candidates.filter((binding) => binding.preview);
  return previews.length === 1 ? previews[0] ?? null : null;
}
