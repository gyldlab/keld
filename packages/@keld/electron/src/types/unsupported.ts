/** The documented shape of one member of a refusing module object. */
export type MemberKind = "method" | "promise" | "property" | "writableProperty";

/** The gyldlab/keld issue that owns a member's implementation, as `GH-<n>`. */
export type TrackingIssue = `GH-${number}`;

/** How the refused member is reached, which decides the sentence in the message. */
export type UnsupportedKind = "method" | "promise" | "property" | "constructor";

/** One row of a binding's member table: its documented shape and its owning issue. */
export interface UnsupportedMember {
  readonly kind: MemberKind;
  readonly ticket: TrackingIssue;
}

/**
 * The public type of a refusing module object: a method or Promise member is a function
 * that never returns normally, and a property has no readable value.
 */
export type UnsupportedSurface<T extends Record<string, UnsupportedMember>> = {
  readonly [K in keyof T]: NonNullable<T[K]>["kind"] extends "promise"
    ? (...args: unknown[]) => Promise<never>
    : NonNullable<T[K]>["kind"] extends "method"
      ? (...args: unknown[]) => never
      : never;
};
