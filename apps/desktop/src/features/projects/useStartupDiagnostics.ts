import { useEffect } from "react";
import { listen } from "../../lib/events";
import { getStartupDiagnostics } from "../../lib/desktop";
import { toAppResponseError, technicalErrorDetail, isNotAdmitted } from "../../lib/errors";
import { applicationStore } from "../../state/application/applicationStore";
import { useApplicationStore } from "../../state/application/useApplicationStore";
import { createProjectionRead } from "../../state/projectionRead";

let label = "";
let consumers = 0;
let stop: (() => void) | undefined;
const reader = createProjectionRead(getStartupDiagnostics,
  diagnostics => applicationStore.setState({ diagnostics }),
  reason => {
    if (isNotAdmitted(reason)) return;
    const error = toAppResponseError(reason, label);
    if (isNotAdmitted(error)) return;
    applicationStore.setState({ diagnostics: [{ id: "startup:diagnostics", code: error.code, scenario: "transport.startupDiagnostics", component: "diagnostics", summary: label, technicalDetail: technicalErrorDetail(reason, label), data: error.data }] });
  });
function refresh() { void reader.refresh(); }

export function useStartupDiagnostics(desktop: boolean, unavailableSummary: string) {
  label = unavailableSummary;
  const diagnostics = useApplicationStore(data => data.diagnostics);
  useEffect(() => {
    if (!desktop) return;
    consumers += 1;
    if (consumers === 1) {
      let disposed = false;
      let unlisten: (() => void) | undefined;
      void listen("sdable-host-diagnostics-changed", refresh).then(dispose => {
        if (disposed) dispose(); else unlisten = dispose;
      }, () => undefined).then(() => {
        if (disposed) return;
        window.addEventListener("focus", refresh);
        refresh();
      });
      stop = () => { disposed = true; unlisten?.(); };
    }
    return () => {
      consumers -= 1;
      if (!consumers) { stop?.(); stop = undefined; window.removeEventListener("focus", refresh); }
    };
  }, [desktop]);
  return diagnostics;
}
