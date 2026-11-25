/** The existing role link retains one exact sweep observation. No new window authority. */
import { stateFreeze } from "@keld/kipc";
import type { WindowEvent, WindowRef } from "./window-codec.ts";

export type MenuQuitCloseFact = "VetoApplied" | "Destroyed" | "Unknown";
const TrustedPromise = Promise;
const schedule = setTimeout;
const clear = clearTimeout;
const CLOSE_BUDGET_MS = 600_000;
function same(a: WindowRef, b: WindowRef): boolean {
  return a.id === b.id && a.incarnation === b.incarnation;
}

/** Arm before sending the quit-owned SweepClose, since facts can precede its ACK. */
export class MenuQuitCloseObservation {
  readonly sequence: bigint;
  readonly window: Readonly<WindowRef>;
  #observed: bigint | undefined;
  #expected: bigint | undefined;
  #veto: bigint | undefined;
  #destroyed = false;
  #ambiguous = false;
  #result: MenuQuitCloseFact | undefined;
  #wait: Promise<MenuQuitCloseFact> | undefined;
  #resolve: ((value: MenuQuitCloseFact) => void) | undefined;
  #timer: ReturnType<typeof setTimeout> | undefined;
  constructor(sequence: bigint, window: WindowRef) {
    this.sequence = sequence;
    this.window = stateFreeze({
      id: window.id,
      incarnation: window.incarnation,
    });
  }
  observe(fact: WindowEvent): void {
    if (fact.variant === "DesktopSnapshot" || !same(fact.window, this.window))
      return;
    if (fact.variant === "CloseRequested") {
      if (this.#observed !== undefined && this.#observed !== fact.close_seq)
        this.#ambiguous = true;
      else this.#observed = fact.close_seq;
    } else if (fact.variant === "Destroyed") this.#destroyed = true;
    this.#evaluate();
  }
  /** Caller has already decoded the exact correlated Host ReplyApplied(Veto). */
  vetoApplied(window: WindowRef, closeSeq: bigint): void {
    if (!same(window, this.window)) return;
    if (this.#veto !== undefined && this.#veto !== closeSeq)
      this.#ambiguous = true;
    else this.#veto = closeSeq;
    this.#evaluate();
  }
  wait(
    sequence: bigint,
    window: WindowRef,
    closeSeq: bigint,
  ): Promise<MenuQuitCloseFact> {
    if (
      sequence !== this.sequence ||
      !same(window, this.window) ||
      closeSeq <= 0n ||
      (this.#expected !== undefined && this.#expected !== closeSeq)
    )
      return TrustedPromise.resolve("Unknown");
    if (this.#wait) return this.#wait;
    this.#expected = closeSeq;
    this.#wait = new TrustedPromise((resolve) => {
      this.#resolve = resolve;
    });
    this.#timer = schedule(() => this.end(), CLOSE_BUDGET_MS);
    this.#evaluate();
    if (this.#result !== undefined) this.#finish(this.#result);
    return this.#wait;
  }
  end(): void {
    this.#finish("Unknown");
  }
  #evaluate(): void {
    if (this.#result !== undefined || this.#expected === undefined) return;
    if (
      this.#ambiguous ||
      (this.#observed !== undefined && this.#observed !== this.#expected) ||
      (this.#veto !== undefined && this.#veto !== this.#expected)
    ) {
      this.#finish("Unknown");
      return;
    }
    if (this.#veto === this.#expected) {
      this.#finish("VetoApplied");
      return;
    }
    if (this.#observed === this.#expected && this.#destroyed)
      this.#finish("Destroyed");
  }
  #finish(result: MenuQuitCloseFact): void {
    this.#result ??= result;
    if (this.#timer !== undefined) clear(this.#timer);
    this.#timer = undefined;
    const resolve = this.#resolve;
    this.#resolve = undefined;
    resolve?.(this.#result);
  }
}
