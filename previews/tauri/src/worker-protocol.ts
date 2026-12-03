import { NativeToolRejection } from "./cua-native.ts";

export async function workerResponse(run: () => Promise<unknown>): Promise<
  { protocolVersion: 1; result: unknown } | { protocolVersion: 1; rejection: { message: string } }
> {
  try { return { protocolVersion: 1, result: await run() }; }
  catch (error) {
    if (!(error instanceof NativeToolRejection)) throw error;
    return { protocolVersion: 1, rejection: { message: error.message } };
  }
}
