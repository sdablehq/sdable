import type { Wire } from "./wire.ts";

type Pending = {
  params: Wire;
  resolve: (result: Wire) => void;
  reject: (error: Error) => void;
  consuming: boolean;
};

export class BoundaryQueue {
  private active = new Map<string, symbol>();
  private pending = new Map<string, Pending>();

  begin(session: string): symbol {
    this.end(session);
    const prompt = Symbol();
    this.active.set(session, prompt);
    return prompt;
  }

  enqueue(params: Wire, admitted?: () => void): Promise<Wire> {
    const session = params.sessionId;
    if (!this.active.has(session)) return Promise.resolve({ outcome: "promptRequired", reason: "noRunningTurn" });
    if (this.pending.has(session)) return Promise.reject(new Error("Steering is already pending for this session"));
    admitted?.();
    return new Promise((resolve, reject) => this.pending.set(session, { params, resolve, reject, consuming: false }));
  }

  take(session: string): Pending | undefined {
    const pending = this.pending.get(session);
    if (!pending || pending.consuming || !this.active.has(session)) return;
    pending.consuming = true;
    return pending;
  }

  settle(session: string, claim: Pending, result: Wire): boolean {
    if (this.pending.get(session) !== claim) return false;
    this.pending.delete(session);
    claim.resolve(result);
    return true;
  }

  fail(session: string, claim: Pending, error: Error): void {
    if (this.pending.get(session) !== claim) return;
    this.pending.delete(session);
    claim.reject(error);
  }

  end(session: string, prompt?: symbol): boolean {
    const active = this.active.get(session);
    if (prompt !== undefined && active !== undefined && active !== prompt) return false;
    this.active.delete(session);
    const pending = this.pending.get(session);
    if (pending?.consuming) this.fail(session, pending, new Error("Turn ended without a confirmed steering receipt"));
    else if (pending) this.settle(session, pending, { outcome: "promptRequired", reason: "noRunningTurn" });
    return true;
  }

  close(): void {
    for (const [session, pending] of this.pending) {
      this.fail(session, pending, new Error("ACP connection closed before steering settlement"));
    }
    this.active.clear();
  }
}
