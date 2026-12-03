import { useEffect, useState } from "react";
import type { Translation } from "../../i18n/locales";
import { WorkspacePreparationPanel } from "./WorkspacePreparationPanel";
import { PreviewRuntimePanel } from "./PreviewRuntimePanel";

type Props = { previewEnabled: boolean; projectId: string; targetRefs: string[]; serviceRevision: number; bundleRevision?: number; t: Translation; onServiceChange: () => Promise<void> };
export function WorkspaceSettingsPanel({ previewEnabled, projectId, targetRefs, serviceRevision, bundleRevision = 0, t, onServiceChange }: Props) {
  const [mounted, setMounted] = useState(false);
  useEffect(() => {
    let secondFrame = 0;
    const firstFrame = requestAnimationFrame(() => {
      secondFrame = requestAnimationFrame(() => setMounted(true));
    });
    return () => { cancelAnimationFrame(firstFrame); cancelAnimationFrame(secondFrame); };
  }, []);
  if (!mounted) return <div className="settings-pane" role="status" aria-busy="true">{t.workspaceSettingsLoading}</div>;
  return <div className="settings-pane workspace-settings">
    {previewEnabled ? <PreviewRuntimePanel projectId={projectId} targetRefs={targetRefs} t={t} onChange={onServiceChange} active serviceRevision={serviceRevision} bundleRevision={bundleRevision} /> : <WorkspacePreparationPanel projectId={projectId} t={t} />}
  </div>;
}
