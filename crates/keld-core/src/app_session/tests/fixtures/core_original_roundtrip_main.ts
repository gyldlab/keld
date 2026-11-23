// Controlled application consumer on the existing real authenticated WorkerLink.
// Production mirrors own decode/apply/dispatch and the physical ring-release hook.
import assert from "node:assert/strict";
import {
  WorkerLink,
  COMPAT_CONTROL_CHANNEL,
  encodeCompatControlRequest,
  decodeCompatControlResponse,
  type CompatControlRequest,
} from "../../../../../../packages/@keld/kipc/src/transport.ts";
import {
  encodeEndpointArguments,
  decodeEndpointArguments,
} from "../../../../../../packages/@keld/kipc/src/endpoint-value-codec.ts";
import { WindowSource } from "../../../../../../packages/@keld/api/src/window-source.ts";
import { CompatSource } from "../../../../../../packages/@keld/api/src/compat-source.ts";
import { attachMirror } from "../../../../../../packages/@keld/api/src/mirror.ts";
import type { WindowRef } from "../../../../../../packages/@keld/api/src/window-codec.ts";

export function attachRoundtrip(link: WorkerLink) {
  const windows = new WindowSource(
    () => undefined,
    true,
    true,
    () => undefined,
  );
  const sender = Object.freeze({ fixture: "actual-original-roundtrip" });
  let expectedWindow: WindowRef | undefined;
  let expectedUrl: string | undefined;
  let consumerCount = 0;
  let releaseCount = 0;
  let observed:
    | {
        webview: number;
        navigation: number;
        message: number;
        url: string;
        origin: string;
        window_id: number;
        window_incarnation: string;
      }
    | undefined;
  let reply: Promise<string> | undefined;
  let released: Promise<void> | undefined;
  const call = (request: CompatControlRequest) =>
    link
      .call(COMPAT_CONTROL_CHANNEL, encodeCompatControlRequest(request), 35_000)
      .then(decodeCompatControlResponse);
  const compat = new CompatSource(
    COMPAT_CONTROL_CHANNEL,
    windows,
    (window) =>
      window.id === expectedWindow?.id &&
      window.incarnation === expectedWindow.incarnation
        ? sender
        : undefined,
    (event, window, captured, current) => {
      assert.equal(++consumerCount, 1, "one actual renderer message");
      assert.equal(captured, sender);
      assert.deepEqual(window, expectedWindow);
      assert.equal(current(window, event.webview, event.navigation), true);
      assert.equal(event.topic, "nativeProbe");
      assert.equal(event.url, expectedUrl);
      assert.equal(event.origin, "file://");
      assert.deepEqual(decodeEndpointArguments(event.payload), [
        "actual-renderer-send",
      ]);
      observed = {
        webview: event.webview,
        navigation: event.navigation,
        message: event.message,
        url: event.url,
        origin: event.origin,
        window_id: window.id,
        window_incarnation: window.incarnation.toString(),
      };
      reply = call({
        variant: "DeliverToOriginalDocument",
        webview: event.webview,
        navigation: event.navigation,
        topic: event.topic,
        payload: encodeEndpointArguments(["actual-renderer-reply"]),
      }).then((response) => {
        assert.equal(response.variant, "Deliver");
        if (response.variant !== "Deliver")
          throw new Error("wrong reply receipt");
        assert.equal(response.disposition.variant, "Consumed");
        return response.disposition.variant;
      });
      // Observe a possible failure without replacing the original promise result.
      void reply.catch(() => undefined);
      return { variant: "Consumed" };
    },
    (request) => {
      assert.equal(++releaseCount, 1, "one actual ring-release request");
      assert.equal(request.variant, "ReleaseConsumed");
      released = call(request).then((response) => {
        assert.equal(response.variant, "Released");
        compat.confirmRelease();
      });
      void released.catch(() => undefined);
    },
  );
  attachMirror(link, windows);
  attachMirror(link, compat, (fact) => compat.released(fact));
  link.onEnd((error) => {
    windows.end(error);
    compat.end();
  });
  return {
    expectWindow(window: WindowRef) {
      expectedWindow = window;
    },
    expectUrl(url: string) {
      expectedUrl = url;
    },
    async report() {
      assert.equal(consumerCount, 1);
      assert.equal(releaseCount, 1);
      assert.ok(observed);
      assert.ok(reply);
      assert.ok(released);
      const [replyDisposition] = await Promise.all([reply, released]);
      assert.equal(compat.hasPendingReleases, false);
      return {
        ...observed,
        consumer_count: consumerCount,
        release_count: releaseCount,
        reply_disposition: replyDisposition,
        pending_releases: compat.hasPendingReleases,
      };
    },
  };
}
