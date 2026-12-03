export function chatWorkspaceHeading(
  change: { title: string } | null,
  sessionTitle: string | null,
  fallbackTitle: string,
  independentContext: string | null,
): { title: string; context: string | null; contextTitle?: string } {
  if (!change) return { title: sessionTitle ?? fallbackTitle, context: independentContext };
  const sessionLabel = sessionTitle ?? fallbackTitle;
  return {
    title: change.title,
    context: sessionLabel,
    contextTitle: sessionLabel,
  };
}
