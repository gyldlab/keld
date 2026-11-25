/** Native-fact observation on the existing shared link; never native authority. */
import {
  linkError,
  stateMap,
  stateMapGet,
  stateMapSet,
  stateMapClear,
  stateMapSize,
  stateMapValues,
  stateFreeze,
  stateWeakMap,
  stateWeakMapGet,
  stateWeakMapSet,
} from "@keld/kipc";
import {
  decodeCompatControlEvent,
  type CompatControlEvent,
  type CompatControlRequest,
  type ConsumerDisposition,
} from "@keld/kipc/compat-control";
import type { MirrorSource } from "./mirror.ts";
import {
  WindowSource,
  PROPOSED_MAX_CUMULATIVE_WINDOW_IDS,
} from "./window-source.ts";
import type { WindowRef } from "./window-codec.ts";

type RendererMessage = Extract<
  CompatControlEvent,
  { variant: "RendererMessage" }
>;
/** @internal Source-owned local observation, not a native lease or grant.
 * Its identity is never serialized or exposed to an application event. */
export interface RetainedCompatDocument {
  readonly current: () => boolean;
}
type DocumentObservation = {
  readonly webview: number;
  readonly windowId: number;
  readonly incarnation: bigint;
  readonly navigation: number;
  readonly retained: RetainedCompatDocument;
  lastDispatchedMessage: number;
};
/** One bounded decoded ring fact, including its endpoint-only consumer outcome. */
export interface CompatFact {
  readonly event: CompatControlEvent;
  disposition?: ConsumerDisposition;
  released?: boolean;
}
export type CompatConsumer = (
  event: CompatControlEvent,
  current: () => boolean,
  retained?: RetainedCompatDocument,
) => ConsumerDisposition;

/**
 * Observes only authenticated Host facts. It mints no navigation/role counter,
 * credential or grant. Final native/world/role/Guard admission stays in Host.
 * One scalar record per native view is bounded by the existing window census.
 */
export class CompatSource implements MirrorSource<CompatFact> {
  readonly #windows: WindowSource;
  readonly #ownerCurrent: () => boolean;
  readonly #documents = stateMap<number, DocumentObservation>();
  // A weak association with the existing ring-owned applied fact, not an
  // additional document registry. Never reconstruct it at dispatch.
  readonly #applied = stateWeakMap<
    CompatFact,
    RetainedCompatDocument | undefined
  >();
  #consumer: CompatConsumer | undefined;
  #release: ((request: CompatControlRequest) => void) | undefined;
  #ended = false;
  constructor(
    readonly channel: number,
    windows: WindowSource,
    consumer: CompatConsumer,
    release: (request: CompatControlRequest) => void,
    ownerCurrent: () => boolean = () => false,
  ) {
    this.#windows = windows;
    this.#ownerCurrent = ownerCurrent;
    this.#consumer = consumer;
    this.#release = release;
  }
  decode(payload: Uint8Array): CompatFact {
    return { event: stateFreeze(decodeCompatControlEvent(payload)) };
  }
  apply(fact: CompatFact): void {
    stateWeakMapSet(this.#applied, fact, undefined);
    if (this.#ended) return;
    const event = fact.event;
    const previous = stateMapGet(this.#documents, event.webview);
    if (event.variant === "DocumentRetired") {
      if (previous)
        this.#windows.retireNativeDocument(
          {
            id: previous.windowId,
            incarnation: previous.incarnation,
          },
          event.navigation,
        );
      return;
    }
    const window = this.#windows.get({
      id: event.window_id,
      incarnation: event.window_incarnation,
    });
    if (!window || window.host_destroyed || !window.document)
      throw linkError(
        "KELD-IPC-005",
        "compat Host fact has no matching committed WindowRef",
      );
    if (event.navigation < window.document.generation) return;
    if (
      event.navigation !== window.document.generation ||
      (event.variant === "RendererMessage" &&
        event.url !== window.document.native_url)
    )
      throw linkError(
        "KELD-IPC-005",
        "compat Host fact differs from native committed document",
      );
    if (previous) {
      if (
        previous.windowId !== event.window_id ||
        previous.incarnation !== event.window_incarnation
      )
        throw linkError(
          "KELD-IPC-005",
          "compat native view changed its WindowRef",
        );
      // These are comparisons of native-owned values, never a JS epoch mint.
      if (event.navigation <= previous.navigation) {
        if (
          event.variant === "RendererMessage" &&
          event.navigation === previous.navigation
        )
          stateWeakMapSet(this.#applied, fact, previous.retained);
        return;
      }
    } else if (
      stateMapSize(this.#documents) >= PROPOSED_MAX_CUMULATIVE_WINDOW_IDS
    ) {
      throw linkError(
        "KELD-IPC-005",
        "compat source exceeds the existing window census",
      );
    }
    // The existing observation allocation, not a copied numeric tuple, is
    // retained across distinct DATA events. A later native commit replaces
    // this allocation. Do not mutate its identity or resurrect an old one.
    const webview = event.webview;
    const windowId = event.window_id;
    const incarnation = event.window_incarnation;
    const navigation = event.navigation;
    const retained: RetainedCompatDocument = stateFreeze({
      current: (): boolean => {
        if (
          !this.#ownerCurrent() ||
          stateMapGet(this.#documents, webview)?.retained !== retained ||
          !this.#isCurrent(webview, navigation)
        )
          return false;
        return (
          this.#uniqueCurrentForWindow({ id: windowId, incarnation })
            ?.retained === retained
        );
      },
    });
    stateMapSet(this.#documents, webview, {
      webview,
      windowId,
      incarnation,
      navigation,
      retained,
      lastDispatchedMessage: 0,
    });
    if (event.variant === "RendererMessage")
      stateWeakMapSet(this.#applied, fact, retained);
  }
  /** Local observation only; the Host must independently recheck before an effect. */
  isCurrent(webview: number, navigation: number): boolean {
    return this.#isCurrent(webview, navigation);
  }
  #isCurrent(webview: number, navigation: number): boolean {
    if (this.#ended) return false;
    const record = stateMapGet(this.#documents, webview);
    if (!record || record.navigation !== navigation) return false;
    try {
      const window = this.#windows.get({
        id: record.windowId,
        incarnation: record.incarnation,
      });
      return (
        window !== undefined &&
        !window.host_destroyed &&
        window.document?.current === true &&
        window.document.generation === navigation
      );
    } catch {
      return false;
    }
  }
  /** Current renderer target from native facts only, with no guessed view ID.
   * The same bounded native-view ledger is the sole owner of this lookup.
   * A missing or ambiguous binding cannot authorize main-to-renderer delivery.
   */
  #uniqueCurrentForWindow(
    ref: Readonly<WindowRef>,
  ): DocumentObservation | undefined {
    if (this.#ended) return undefined;
    let selected: DocumentObservation | undefined;
    for (const record of stateMapValues(this.#documents)) {
      if (
        record.windowId !== ref.id ||
        record.incarnation !== ref.incarnation ||
        !this.#isCurrent(record.webview, record.navigation)
      )
        continue;
      if (selected) return undefined;
      selected = record;
    }
    return selected;
  }
  captureForWindow(
    ref: Readonly<WindowRef>,
  ):
    | Readonly<{ webview: number; navigation: number; current(): boolean }>
    | undefined {
    const selected = this.#uniqueCurrentForWindow(ref);
    if (!selected) return undefined;
    const { webview, navigation, windowId, incarnation } = selected;
    const current = (): boolean => {
      // Recheck unique ownership after async handoff. A second current native
      // view for this window cannot inherit the already-captured delivery.
      return (
        this.#uniqueCurrentForWindow({ id: windowId, incarnation }) === selected
      );
    };
    return stateFreeze({ webview, navigation, current });
  }
  dispatch(fact: CompatFact): void {
    const event = fact.event;
    // Binding and retirement are Host metadata, not renderer DATA. They never
    // invoke an application consumer or advance its message sequence.
    if (event.variant !== "RendererMessage") return;
    const record = stateMapGet(this.#documents, event.webview);
    if (
      !this.isCurrent(event.webview, event.navigation) ||
      !record ||
      event.message <= record.lastDispatchedMessage
    ) {
      fact.disposition = { variant: "NoListener" };
      return;
    }
    record.lastDispatchedMessage = event.message;
    const webview = event.webview,
      navigation = event.navigation;
    try {
      // A retained observation accompanies only the matching source fact.
      // Existing reply/destroy eligibility stays unchanged; comparison is
      // separately fail-closed and cannot grant or perform an effect.
      const applied = stateWeakMapGet(this.#applied, fact);
      const retained =
        applied === record.retained &&
        record.windowId === event.window_id &&
        record.incarnation === event.window_incarnation &&
        record.navigation === navigation
          ? applied
          : undefined;
      fact.disposition = this.#consumer?.(
        event,
        () => this.isCurrent(webview, navigation),
        retained,
      ) ?? { variant: "NoListener" };
    } catch {
      fact.disposition = {
        variant: "Refused",
        error: {
          code: "KELD-IPC-005",
          message: "application main listener threw during dispatch",
        },
      };
    }
  }
  /** Called by the shared ring only after both physical read counters advance. */
  released(fact: CompatFact): void {
    if (fact.released) return;
    fact.released = true;
    if (this.#ended || fact.event.variant !== "RendererMessage") return;
    const event = fact.event;
    this.#release?.({
      variant: "ReleaseConsumed",
      webview: event.webview,
      navigation: event.navigation,
      message: event.message,
      disposition: fact.disposition ?? { variant: "NoListener" },
    });
  }
  end(): void {
    this.#ended = true;
    stateMapClear(this.#documents);
    this.#consumer = undefined;
    this.#release = undefined;
  }
}
