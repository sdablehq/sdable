import { Component, useEffect, type ErrorInfo, type ReactNode } from "react";
import { Toast } from "@base-ui/react/toast";
import { ErrorProjection } from "./ErrorProjection";
import { ErrorNotificationPortal } from "./ErrorNotificationPortal";
import { CancelledIcon, CloseIcon, WarningIcon } from "./icons";
import { dismissError, errorReporter, type ErrorReport } from "../../lib/errorReporting";
import { errorPresentation } from "../../lib/errors";
import "./error-notifications.scss";

type NotificationOutletState = { failed: boolean };

class NotificationOutletBoundary extends Component<{ children: ReactNode }, NotificationOutletState> {
  override state: NotificationOutletState = { failed: false };

  static getDerivedStateFromError(): NotificationOutletState {
    return { failed: true };
  }

  override componentDidCatch(error: Error, info: ErrorInfo) {
    console.error("Sdable error notification outlet failed", error, info);
  }

  override render() {
    return this.state.failed ? null : this.props.children;
  }
}

function Messages() {
  const { toasts, add, close } = Toast.useToastManager<ErrorReport>();
  useEffect(() => errorReporter.subscribe(report => {
    if (report.dismissed) { close(report.id); return; }
    add({ id: report.id, title: report.title,
      description: errorPresentation(report.error, report.fallback, report.locale).summary,
      type: report.severity, timeout: 0, priority: "low", data: report,
      onClose: () => dismissError(report.id),
    });
  }), [add, close]);
  const label = toasts[0]?.data?.locale === "en-US" ? "Notifications" : "消息通知";
  return <ErrorNotificationPortal label={label}>
    {toasts.map(toast => <Toast.Root key={toast.id} toast={toast} className="error-notification" swipeDirection={[]}>
      <Toast.Content className="error-notification__content">
        {toast.type === "warning"
          ? <WarningIcon className="error-notification__icon" size={20} aria-hidden="true" />
          : <CancelledIcon className="error-notification__icon" size={20} aria-hidden="true" />}
        <Toast.Title className="error-notification__announcement" />
        <Toast.Description className="error-notification__announcement" />
        {toast.data && <ErrorProjection {...toast.data} title={String(toast.title)} compact announce={false} />}
        <Toast.Close className="error-notification__close" aria-hidden={false} aria-label={toast.type === "warning"
          ? (toast.data?.locale === "en-US" ? "Dismiss warning" : "关闭警告提示")
          : (toast.data?.locale === "en-US" ? "Dismiss error" : "关闭错误提示")}><CloseIcon size={16} aria-hidden="true" /></Toast.Close>
      </Toast.Content>
    </Toast.Root>)}
  </ErrorNotificationPortal>;
}

export function ErrorNotifications({ children }: { children: ReactNode }) {
  return <Toast.Provider timeout={0} limit={3}>{children}<NotificationOutletBoundary><Messages /></NotificationOutletBoundary></Toast.Provider>;
}
