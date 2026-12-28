import type {
  ELECTRON_PATH_NAMES,
  NAME_ASSIGNMENT_REFUSED,
  SESSION_FACT_NOT_DELIVERED,
  UNKNOWN_PATH_NAME,
} from "../app-session-facts.ts";

/** One Host-minted fact; each session-fact member of `app` reads exactly one. */
export type AppSessionFact =
  | "name"
  | "version"
  | "appPath"
  | "locale"
  | "isPackaged"
  | `path.${ElectronPathName}`;

/** The two Electron `app` properties this slice defines as accessors. */
export interface AppSessionFactAccessors {
  /** Electron's read-only boolean property. Reading fails closed (KELD-COMPAT-040). */
  readonly isPackaged: boolean;
  /**
   * Electron defines `app.name` as an accessor with a `setName` setter. Reading
   * fails closed (KELD-COMPAT-040); assigning is refused (KELD-COMPAT-042).
   */
  name: string;
}

export type AppSessionFactCode =
  | typeof SESSION_FACT_NOT_DELIVERED
  | typeof UNKNOWN_PATH_NAME
  | typeof NAME_ASSIGNMENT_REFUSED;

export type ElectronPathName = (typeof ELECTRON_PATH_NAMES)[number];
