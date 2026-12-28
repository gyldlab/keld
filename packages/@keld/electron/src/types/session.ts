import type { defaultSession } from "../session.ts";

/** One after-Ready facade identity; it conveys no native session/storage authority. */
export type DefaultSession = typeof defaultSession;

/** Recorded filter shape. Its patterns grant nothing and are never retained. */
export interface WebRequestFilter {
  readonly urls?: readonly string[];
}

/** A listener accepted for the declared divergence and never retained/invoked. */
export type WebRequestListener = (...args: never[]) => unknown;
