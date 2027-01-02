import {
  encodeCallError,
  FrameKind,
  MAX_FRAME_LEN,
  type WorkerCallReply,
} from "@keld/kipc";
import {
  dispatchApplicationCall,
  noApplicationHandlerRegistered,
} from "./channels.ts";
import type { EchoCallHandler } from "./types/channels.ts";

/**
 * The answer rule for one host Echo CALL (KEL-142; GH-527 §4.6): the
 * application handler's bytes as a REPLY; a `KELD-API-002` ERR when no handler
 * is registered, so no app code ran; otherwise a `KELD-API-001` ERR when the
 * call fails or answers above `MAX_FRAME_LEN` (GH-1095 §4.2). The transport
 * Worker has already validated the CALL (§4.7) and writes the answer with its
 * channel and correlation id.
 */
export async function resolveEchoCall(
  channel: number,
  payload: Uint8Array,
  handler: EchoCallHandler | undefined,
): Promise<WorkerCallReply> {
  // Only the registry, read before the dispatcher runs, proves that no app code
  // ran. An error thrown after that point proves nothing, whatever its class.
  if (
    handler === dispatchApplicationCall &&
    noApplicationHandlerRegistered(channel)
  ) {
    return {
      kind: FrameKind.Err,
      payload: encodeCallError(
        "KELD-API-002",
        "KELD-API-002: application channel has no registered handler; no application code ran",
      ),
    };
  }
  try {
    if (!handler) throw new Error("Echo handler is not registered");
    const reply = await handler(channel, payload);
    if (reply.byteLength > MAX_FRAME_LEN) {
      throw new Error("Echo reply exceeds MAX_FRAME_LEN");
    }
    return { kind: FrameKind.Reply, payload: reply };
  } catch {
    return {
      kind: FrameKind.Err,
      payload: encodeCallError(
        "KELD-API-001",
        "KELD-API-001: application channel call failed",
      ),
    };
  }
}
