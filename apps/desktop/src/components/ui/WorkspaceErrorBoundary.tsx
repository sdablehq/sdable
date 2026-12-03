import { Component, type ErrorInfo, type ReactNode } from "react";
import { ErrorProjection } from "./ErrorProjection";
import { ActionButton } from "./ActionButton";
import { reportError } from "../../lib/errorReporting";

type WorkspaceErrorBoundaryProps = {
  children: ReactNode;
  title: string;
  description: string;
  retryLabel: string;
};

type WorkspaceErrorBoundaryState = {
  error: Error | null;
};

export class WorkspaceErrorBoundary extends Component<WorkspaceErrorBoundaryProps, WorkspaceErrorBoundaryState> {
  override state: WorkspaceErrorBoundaryState = { error: null };

  static getDerivedStateFromError(error: Error): WorkspaceErrorBoundaryState {
    return { error };
  }

  override componentDidCatch(error: Error, info: ErrorInfo) {
    reportError(error, { title: this.props.title, fallback: this.props.description });
    console.error("Sdable Project workspace render failed", error, info);
  }

  override render() {
    const { error } = this.state;
    if (!error) return this.props.children;
    return <main className="workspace-error" role="alert">
      <div className="workspace-error__card">
        <strong>{this.props.title}</strong>
        <p>{this.props.description}</p>
        <ErrorProjection error={error} title={this.props.title} fallback={this.props.description} />
        <ActionButton type="button" purpose="manage" onClick={() => this.setState({ error: null })}>{this.props.retryLabel}</ActionButton>
      </div>
    </main>;
  }
}
