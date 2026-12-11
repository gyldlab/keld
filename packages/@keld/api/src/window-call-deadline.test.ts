import { expect, test } from "bun:test";
import { WINDOW_CHANNEL, type WorkerLink } from "@keld/kipc";
import { LifecycleLink } from "./link.ts";
import type { WindowRequest } from "./window-codec.ts";
import { WindowSource } from "./window-source.ts";

test("only blocking Windows preload Create forwards the GH-528 caller deadline", async () => {
  const calls: {
    mode: "blocking" | "async";
    channel: number;
    payload: number[];
    deadline: number;
  }[] = [];
  const link = {
    callBlocking(channel, payload, deadline) {
      calls.push({
        mode: "blocking",
        channel,
        payload: [...payload],
        deadline,
      });
      // WindowResponse::Created(window 7, incarnation 1) or ::Destroyed.
      return payload[0] === 5 ? Uint8Array.of(7) : Uint8Array.of(0, 7, 1);
    },
    async call(channel, payload, deadline) {
      calls.push({ mode: "async", channel, payload: [...payload], deadline });
      return Uint8Array.of(0, 7, 1);
    },
  } satisfies Pick<WorkerLink, "callBlocking" | "call">;
  // Observe the adapter's call boundary without connecting a transport peer.
  const session: LifecycleLink = Reflect.construct(LifecycleLink, [
    link,
    new WindowSource(() => {}),
  ]);

  const bounds = { width: 1, height: 2, x: null, y: null };
  const original: WindowRequest = {
    variant: "CreateWithPreload",
    ...bounds,
    preload_absolute: "/p",
    additional_arguments: [],
  };
  const window = { id: 7, incarnation: 1n };
  const created = { variant: "Created", window } as const;
  expect(session.callWindowBlocking({ variant: "Create", ...bounds })).toEqual(
    created,
  );
  expect(session.callWindowBlocking(original)).toEqual(created);
  expect(session.callWindowBlocking({ variant: "Destroy", window })).toEqual({
    variant: "Destroyed",
  });
  expect(await session.callWindow(original)).toEqual(created);

  const originalPayload = [6, 1, 2, 0, 0, 2, 47, 112, 0];
  expect(calls).toEqual([
    {
      mode: "blocking",
      channel: WINDOW_CHANNEL,
      payload: [0, 1, 2, 0, 0],
      deadline: 5_000,
    },
    {
      mode: "blocking",
      channel: WINDOW_CHANNEL,
      payload: originalPayload,
      deadline: process.platform === "win32" ? 60_000 : 5_000,
    },
    {
      mode: "blocking",
      channel: WINDOW_CHANNEL,
      payload: [5, 7, 1],
      deadline: 5_000,
    },
    {
      mode: "async",
      channel: WINDOW_CHANNEL,
      payload: originalPayload,
      deadline: 5_000,
    },
  ]);
});
