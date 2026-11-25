// One API-preloaded MenuOnly client, using the authenticated role link.
// Host and GH531 own the positive authority. No legacy Quit fallback.
import { stateApply, stateFreeze } from "@keld/kipc";
import {
  validateMenuQuitReplyForRequest,
  validateMenuQuitQueryReply,
  type MenuQuitOperation,
  type MenuQuitReply,
  type MenuQuitWindowRef,
} from "@keld/kipc/runtime-process-facts";
const MAX_U64 = (1n << 64n) - 1n;
const TrustedPromise = Promise;
const trustedThen = Promise.prototype.then;
const apply = stateApply;
const fail = (message: string) => new Error(`MenuOnly Quit: ${message}`);
type Terminal = "Canceled" | "Retained" | "RetiredUnadmitted";
type CloseFact = "VetoApplied" | "Destroyed" | "Unknown";
export interface MenuOnlyAdmittedLink {
  isCurrent(): boolean;
  ownsGeneration(): boolean;
  // A failed Call does not imply no effect. The adapter must prove ordered
  // same-link dispatch before exposing a single Query for that operation.
  call(
    op: Exclude<MenuQuitOperation, { variant: "Query" }>,
  ): Promise<MenuQuitReply>;
  orderedQuery(
    original: Exclude<MenuQuitOperation, { variant: "Query" }>,
    query: Extract<MenuQuitOperation, { variant: "Query" }>,
  ): Promise<MenuQuitReply>;
  liveWindows(): readonly MenuQuitWindowRef[];
  // Must bind the observation to this Q, WindowRef/incarnation and close_seq.
  observeClose(
    sequence: bigint,
    window: MenuQuitWindowRef,
    closeSeq: bigint,
  ): Promise<CloseFact>;
}
export interface MenuOnlyEvents {
  beforeQuit(): boolean;
  willQuit(): boolean;
  quit(exitCode: 0): void;
}
interface Attempt {
  promise: Promise<void>;
  resolve: () => void;
  reject: (error: unknown) => void;
  q: bigint | null;
  native: bigint | null;
  begun: boolean;
  prepared: bigint | null;
  binding: Promise<void> | null;
  bindOpen: boolean;
  wireBusy: boolean;
  closing: boolean;
  done: boolean;
}
export function createMenuOnlyClient(
  link: MenuOnlyAdmittedLink,
  events: MenuOnlyEvents,
) {
  let h = 0n,
    active: Attempt | null = null,
    terminal = false,
    unknown = false;
  const current = () => {
    if (!link.isCurrent()) throw fail("role retired");
  };
  const validId = (n: bigint) =>
    typeof n === "bigint" && n > 0n && n <= MAX_U64;
  const rejected = (message: string) =>
    new TrustedPromise<void>((_, reject) => reject(fail(message)));
  function veto(callback: () => boolean): boolean {
    try {
      return callback() === true;
    } catch {
      return true;
    }
  }
  function allocate(a: Attempt): bigint {
    if (h === MAX_U64) throw fail("sequence exhausted");
    const q = h + 1n;
    a.q = q;
    return q;
  }
  function make(n: bigint | null): Attempt {
    let resolve!: () => void, reject!: (error: unknown) => void;
    const promise = new TrustedPromise<void>((ok, bad) => {
      resolve = ok;
      reject = bad;
    });
    return {
      promise,
      resolve,
      reject,
      q: null,
      native: n,
      begun: false,
      prepared: null,
      binding: null,
      bindOpen: false,
      wireBusy: false,
      closing: false,
      done: false,
    };
  }
  function resolved(a: Attempt) {
    if (a.done) return;
    a.done = true;
    if (active === a) active = null;
    a.resolve();
  }
  function failed(a: Attempt, error: unknown) {
    if (a.done) return;
    a.done = true;
    unknown = true;
    a.reject(error); /* retain active/unknown: no fresh wire Q */
  }
  function definitiveRefusal(a: Attempt, message: string) {
    if (a.done) return;
    a.done = true;
    if (active === a) active = null;
    a.reject(fail(message));
  }
  function requireActive(a: Attempt, accepted = false) {
    if (accepted) {
      if (!link.ownsGeneration()) throw fail("terminal receipt owner retired");
    } else current();
    if (active !== a || a.done || unknown || terminal)
      throw fail("attempt not current");
  }
  async function wire(
    a: Attempt,
    op: Exclude<MenuQuitOperation, { variant: "Query" }>,
  ): Promise<MenuQuitReply> {
    requireActive(a);
    if (a.wireBusy) throw fail("another operation has not settled");
    a.wireBusy = true;
    try {
      let v: MenuQuitReply;
      let queried = false;
      const reconcile = async () => {
        requireActive(a);
        const query = {
          variant: "Query",
          sequence: op.sequence,
          receipt_kind: { variant: op.variant },
        } as const;
        const result = await link.orderedQuery(op, query);
        validateMenuQuitQueryReply(op, query, result);
        return result;
      };
      try {
        v = await link.call(op);
      } catch {
        queried = true;
        v = await reconcile();
      }
      validateMenuQuitReplyForRequest(op, v);
      // Even a direct NotAdmitted Begin reply needs the explicit Core Query
      // barrier. Never consume a second Query if timeout reconciliation did it.
      if (
        !queried &&
        op.variant === "Begin" &&
        v.phase.variant === "NotAdmitted"
      ) {
        v = await reconcile();
        validateMenuQuitReplyForRequest(op, v);
      }
      // A genuine Commit ACK may be drained with EOF. Its exact generation
      // still owns this terminal receipt, even after call admission closed.
      const accepted =
        op.variant === "Commit" &&
        v.phase.variant === "Accepted" &&
        v.receipt.variant === "Accepted";
      requireActive(a, accepted);
      if (v.sequence !== a.q) throw fail("wrong sequence");
      return v;
    } finally {
      a.wireBusy = false;
    }
  }
  async function retire(a: Attempt): Promise<void> {
    const v = await wire(a, { variant: "RetireUnadmitted", sequence: a.q! });
    if (
      v.phase.variant !== "Settled" ||
      v.phase.outcome.variant !== "RetiredUnadmitted" ||
      (v.receipt.variant !== "RetiredUnadmitted" &&
        v.receipt.variant !== "Settled")
    )
      throw fail("unadmitted retirement unknown");
    h = a.q!;
    definitiveRefusal(a, "Begin not admitted; sequence retired");
  }
  async function settle(
    a: Attempt,
    outcome: Exclude<Terminal, "RetiredUnadmitted">,
  ): Promise<void> {
    const v = await wire(a, {
      variant: "Settle",
      sequence: a.q!,
      outcome: { variant: outcome },
    });
    if (
      v.phase.variant !== "Settled" ||
      v.phase.outcome.variant !== outcome ||
      v.receipt.variant !== "Settled" ||
      v.receipt.outcome.variant !== outcome
    )
      throw fail("settlement unknown");
    h = a.q!;
    resolved(a);
  }
  async function cancel(a: Attempt): Promise<void> {
    a.closing = false;
    a.bindOpen = false;
    if (a.binding) await a.binding;
    const v = await wire(a, {
      variant: "Cancel",
      sequence: a.q!,
      prepared: a.prepared,
    });
    if (v.phase.variant === "Canceled" && v.receipt.variant === "Canceled")
      return settle(a, "Canceled");
    if (v.phase.variant === "Retained" && v.receipt.variant === "Retained")
      return settle(a, "Retained");
    throw fail("cancellation unknown");
  }
  async function bind(a: Attempt, n: bigint): Promise<void> {
    const v = await wire(a, {
      variant: "BindNative",
      sequence: a.q!,
      native_intent: n,
    });
    if (
      v.receipt.variant !== "NativeBound" ||
      v.receipt.native_intent !== n ||
      v.native_intent !== n ||
      (v.phase.variant !== "Begun" &&
        v.phase.variant !== "Sweeping" &&
        v.phase.variant !== "Prepared" &&
        v.phase.variant !== "Invalidated")
    )
      throw fail("native binding refused or unknown");
    a.native = n;
  }
  async function run(a: Attempt): Promise<void> {
    const q = allocate(a);
    const first = await wire(a, {
      variant: "Begin",
      sequence: q,
      native_intent: a.native,
    });
    if (
      first.phase.variant === "NotAdmitted" &&
      (first.receipt.variant === "NoReceipt" ||
        first.receipt.variant === "Refused")
    )
      return retire(a);
    if (
      first.phase.variant !== "Begun" ||
      first.receipt.variant !== "Begun" ||
      first.receipt.native_intent !== a.native ||
      first.native_intent !== a.native
    )
      throw fail("Begin refused or unknown");
    a.begun = true;
    a.bindOpen = a.native === null;
    if (a.native !== null && veto(events.beforeQuit)) return cancel(a);
    a.closing = true;
    if (a.binding) await a.binding;
    requireActive(a);
    const windows = link.liveWindows();
    if (windows.length > 1) return cancel(a);
    if (windows.length === 1) {
      const w = windows[0]!;
      const close = await wire(a, {
        variant: "SweepClose",
        sequence: q,
        window: w,
      });
      if (
        close.phase.variant === "Retained" &&
        close.receipt.variant === "Retained"
      )
        return settle(a, "Retained");
      if (
        close.phase.variant !== "Sweeping" ||
        (close.receipt.variant !== "CloseRequested" &&
          close.receipt.variant !== "CloseMerged")
      )
        throw fail("close ownership unknown");
      const fact = await link.observeClose(q, w, close.receipt.close_seq);
      requireActive(a);
      if (fact === "VetoApplied") return cancel(a);
      if (fact !== "Destroyed") throw fail("physical close unknown");
    }
    a.bindOpen = false;
    if (a.binding) await a.binding;
    const prep = await wire(a, { variant: "Prepare", sequence: q });
    if (
      prep.phase.variant === "Retained" &&
      prep.receipt.variant === "Retained"
    )
      return settle(a, "Retained");
    if (prep.receipt.variant !== "Prepared") throw fail("Prepare unknown");
    a.prepared = prep.receipt.prepared;
    if (
      prep.phase.variant === "Invalidated" &&
      prep.phase.prepared === a.prepared
    )
      return cancel(a);
    if (prep.phase.variant !== "Prepared" || prep.phase.prepared !== a.prepared)
      throw fail("Prepared receipt is stale");
    if (veto(events.willQuit)) return cancel(a);
    const committed = await wire(a, {
      variant: "Commit",
      sequence: q,
      prepared: a.prepared,
    });
    if (
      committed.phase.variant === "Retained" &&
      committed.receipt.variant === "Retained"
    )
      return settle(a, "Retained");
    if (
      committed.phase.variant === "Canceled" &&
      committed.receipt.variant === "Canceled"
    )
      return settle(a, "Canceled");
    if (
      committed.phase.variant !== "Accepted" ||
      committed.receipt.variant !== "Accepted"
    )
      throw fail("terminal outcome unknown");
    terminal = true;
    try {
      events.quit(0);
    } catch {
      /* accepted terminal cannot be canceled by listener */
    }
    resolved(a);
  }
  function start(a: Attempt) {
    apply(trustedThen, run(a), [() => {}, (e: unknown) => failed(a, e)]);
  }
  function quit(): Promise<void> {
    if (terminal || unknown) return rejected("terminal or unresolved attempt");
    if (active) return active.promise;
    if (!link.isCurrent()) return rejected("role retired");
    const a = make(null);
    active = a;
    // Public programmatic before-quit is synchronous; local veto consumes no Q.
    if (veto(events.beforeQuit)) {
      resolved(a);
      return a.promise;
    }
    a.closing = true;
    start(a);
    return a.promise;
  }
  function nativeIntent(n: bigint): Promise<void> {
    if (terminal || unknown) return rejected("terminal or unresolved attempt");
    if (!validId(n) || !link.isCurrent())
      return rejected("native intent unavailable");
    if (active) {
      const a = active;
      if (a.native === n) return a.promise;
      if (
        !a.begun ||
        !a.bindOpen ||
        a.native !== null ||
        a.binding ||
        a.wireBusy
      )
        return rejected("native binding unavailable");
      a.bindOpen = false;
      a.binding = bind(a, n);
      apply(trustedThen, a.binding, [() => {}, (e: unknown) => failed(a, e)]);
      return a.promise;
    }
    const a = make(n);
    active = a;
    start(a);
    return a.promise;
  }
  return stateFreeze({
    quit,
    nativeIntent,
    closing: () => active?.closing === true,
  });
}
