/** Host-fact observation on the shared compat channel; never native authority. */
import {
  linkError,
  stateApply,
  stateMap,
  stateMapGet,
  stateMapSet,
  stateMapClear,
  stateMapSize,
  stateFreeze,
} from "@keld/kipc";
import {
  decodeCompatControlEvent,
  type CompatControlEvent,
  type CompatControlRequest,
  type ConsumerDisposition,
} from "@keld/kipc/compat-control";
import type { MirrorSource } from "./mirror.ts";
import {
  PROPOSED_MAX_CUMULATIVE_WINDOW_IDS,
  WindowSource,
} from "./window-source.ts";
import type { WindowRef } from "./window-codec.ts";

type Message = Extract<CompatControlEvent, { variant: "RendererMessage" }>;
type Sequence = { navigation: number; message: number };

// The verified bootstrap evaluates this before app code can replace lookup owners.
const readWindow = WindowSource.prototype.get;
const readView = WindowSource.prototype.getByWebview;
const retireDocument = WindowSource.prototype.retireNativeDocument;

/** A decoded fact retained by the existing WorkerLink ring. */
export interface CompatFact {
  readonly event: CompatControlEvent;
  window?: Readonly<WindowRef>;
  sender?: object;
  ignored?: boolean;
  disposition?: ConsumerDisposition;
  released?: boolean;
}

/** Internal capture must never invoke application code while applying a fact. */
export type CompatConsumer = (
  event: Message,
  window: Readonly<WindowRef>,
  sender: object,
  current: (
    window: Readonly<WindowRef>,
    webview: number,
    navigation: number,
  ) => boolean,
) => ConsumerDisposition;

/** Correlates sealed channel-7 facts with the single canonical WindowSource. */
export class CompatSource implements MirrorSource<CompatFact> {
  readonly #windows: WindowSource;
  readonly #sequences = stateMap<number, Sequence>();
  #captureSender:
    ((window: Readonly<WindowRef>) => object | undefined) | undefined;
  #consumer: CompatConsumer | undefined;
  #release: ((request: CompatControlRequest) => void) | undefined;
  #pendingReleases = 0;
  #ended = false;
  #failure: Error | undefined;
  readonly #current = (
    window: Readonly<WindowRef>,
    webview: number,
    navigation: number,
  ): boolean => {
    if (this.#ended || this.#failure !== undefined) return false;
    try {
      const snapshot = stateApply(readWindow, this.#windows, [window]);
      return (
        snapshot !== undefined &&
        !snapshot.host_destroyed &&
        snapshot.webview === webview &&
        snapshot.document?.current === true &&
        snapshot.document.generation === navigation
      );
    } catch {
      return false;
    }
  };

  constructor(
    readonly channel: number,
    windows: WindowSource,
    captureSender: (window: Readonly<WindowRef>) => object | undefined,
    consumer: CompatConsumer,
    release: (request: CompatControlRequest) => void,
  ) {
    this.#windows = windows;
    this.#captureSender = captureSender;
    this.#consumer = consumer;
    this.#release = release;
  }

  decode(payload: Uint8Array): CompatFact {
    return { event: stateFreeze(decodeCompatControlEvent(payload)) };
  }

  apply(fact: CompatFact): void {
    if (this.#ended || this.#failure !== undefined)
      throw linkError("KELD-IPC-005", "compat source has ended");
    const event = fact.event;
    const snapshot = stateApply(readView, this.#windows, [event.webview]);
    if (event.variant === "DocumentRetired") {
      if (snapshot)
        stateApply(retireDocument, this.#windows, [
          snapshot.window,
          event.navigation,
        ]);
      return;
    }
    if (!snapshot || !snapshot.document)
      throw linkError(
        "KELD-IPC-005",
        "compat DATA has no bound native document",
      );
    const document = snapshot.document;
    const sequence = stateMapGet(this.#sequences, event.webview);
    if (
      sequence &&
      (event.navigation < sequence.navigation ||
        (event.navigation === sequence.navigation &&
          event.message <= sequence.message))
    )
      throw linkError(
        "KELD-IPC-005",
        "compat DATA repeated an observed identity",
      );
    if (event.navigation > document.generation)
      throw linkError(
        "KELD-IPC-005",
        "compat DATA precedes its native document",
      );
    if (
      !sequence &&
      stateMapSize(this.#sequences) >= PROPOSED_MAX_CUMULATIVE_WINDOW_IDS
    )
      throw linkError(
        "KELD-IPC-005",
        "compat sequence census exceeds its window bound",
      );
    if (sequence) {
      sequence.navigation = event.navigation;
      sequence.message = event.message;
    } else {
      stateMapSet(this.#sequences, event.webview, {
        navigation: event.navigation,
        message: event.message,
      });
    }
    if (event.navigation < document.generation || !document.current) {
      fact.ignored = true;
      this.#pendingReleases += 1;
      return;
    }
    fact.window = snapshot.window;
    fact.sender = this.#captureSender?.(snapshot.window);
    this.#pendingReleases += 1;
  }

  /** Bind only this already-retained fact before the wrapper invokes user code. */
  bindPendingFacade(
    fact: CompatFact,
    ref: Readonly<WindowRef>,
    sender: object,
  ): void {
    const window = fact.window;
    if (
      this.#ended ||
      this.#failure !== undefined ||
      fact.released ||
      fact.sender ||
      !window ||
      window.id !== ref.id ||
      window.incarnation !== ref.incarnation
    )
      return;
    fact.sender = sender;
  }

  dispatch(fact: CompatFact): void {
    const event = fact.event;
    if (event.variant !== "RendererMessage") return;
    const window = fact.window,
      sender = fact.sender;
    if (this.#ended || this.#failure !== undefined || fact.ignored) {
      fact.disposition = { variant: "NoListener" };
      return;
    }
    if (!window || !sender) {
      fact.disposition = { variant: "NoListener" };
      this.abort(
        linkError("KELD-IPC-005", "compat DATA lost its original facade"),
      );
      return;
    }
    // App exceptions retain their identity through WorkerLink's canonical
    // dispatch/finally-release path. A listener throw is not a codec refusal.
    fact.disposition = { variant: "Consumed" };
    fact.disposition = this.#consumer?.(
      event,
      window,
      sender,
      this.#current,
    ) ?? { variant: "NoListener" };
  }

  /** Called only after the canonical ring's physical counters advance. */
  released(fact: CompatFact): void {
    if (fact.released) return;
    fact.released = true;
    fact.sender = undefined;
    if (!this.#ended && this.#failure !== undefined) throw this.#failure;
    const event = fact.event;
    if (this.#ended || event.variant !== "RendererMessage") return;
    this.#release?.({
      variant: "ReleaseConsumed",
      webview: event.webview,
      navigation: event.navigation,
      message: event.message,
      disposition: fact.disposition ?? { variant: "NoListener" },
    });
  }

  get hasPendingReleases(): boolean {
    return this.#pendingReleases !== 0;
  }

  /** Only a checked Released reply closes the outstanding release operation. */
  confirmRelease(): void {
    if (this.#pendingReleases === 0)
      throw linkError("KELD-IPC-005", "compat release has no applied DATA");
    this.#pendingReleases -= 1;
  }

  /** Stop app dispatch before a materialization failure closes the link. */
  abort(error: Error): void {
    if (this.#ended || this.#failure !== undefined) return;
    this.#failure = error;
    this.#captureSender = undefined;
    this.#consumer = undefined;
  }

  end(): void {
    this.#ended = true;
    // The operations are abandoned with the retired link; this never confirms
    // a Host release or refunds any Host-owned physical reservation.
    this.#pendingReleases = 0;
    this.#failure = undefined;
    stateMapClear(this.#sequences);
    this.#captureSender = undefined;
    this.#consumer = undefined;
    this.#release = undefined;
  }
}
