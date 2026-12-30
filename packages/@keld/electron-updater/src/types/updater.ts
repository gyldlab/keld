/**
 * Public types of the inert `electron-updater` adapter (GH-491,
 * `docs/specs/gh491-inert-electron-updater-adapter.md` §4.3).
 *
 * Shapes mirror electron-updater 6.8.9 (`out/types.d.ts`, `out/AppUpdater.d.ts`,
 * `out/AppAdapter.d.ts`) and builder-util-runtime 9.7.0 (`out/updateInfo.d.ts`,
 * `out/ProgressCallbackTransform.d.ts`, `out/publishOptions.d.ts`) for the
 * members draw.io touches. Upstream `any` parameters are `unknown` here. Nothing
 * in this package ever produces an `UpdateInfo`; the types exist so listener
 * signatures typecheck.
 */
/**
 * The application facts the adapter reads: the two upstream `AppAdapter`
 * members this slice can observe (spec §4.2 D3).
 */
export interface AppAdapter {
  /** Electron `app.isPackaged`; upstream's gate compares it with `=== true`. */
  readonly isPackaged: boolean;
  /**
   * Electron `app.quit()`. The inert adapter never calls it; the member exists
   * so the no-quit contract of `quitAndInstall` is observable.
   */
  quit(): void | Promise<void>;
}

/** Upstream `AppUpdaterEvents`, as a Node `EventEmitter` argument-tuple map. */
export type AppUpdaterEventMap = {
  "appimage-filename-updated": [path: string];
  "checking-for-update": [];
  "download-progress": [info: ProgressInfo];
  error: [error: Error, message?: string];
  login: [info: LoginAuthInfo, callback: LoginCallback];
  "update-available": [info: UpdateInfo];
  "update-cancelled": [info: UpdateInfo];
  "update-downloaded": [event: UpdateDownloadedEvent];
  "update-not-available": [info: UpdateInfo];
};

/** Upstream `DownloadNotification`, the optional `checkForUpdatesAndNotify` argument. */
export interface DownloadNotification {
  body: string;
  title: string;
}

/** `setFeedURL` accepts a generic server URL string or a provider configuration. */
export type FeedOptions = string | PublishConfiguration;

/**
 * `{ info(), warn(), error() }` plus an optional `debug()`: upstream accepts
 * electron-log, winston or any object of this shape.
 */
export interface Logger {
  debug?(message: string): void;
  error(message?: unknown): void;
  info(message?: unknown): void;
  warn(message?: unknown): void;
}

/** Electron `AuthInfo` subset carried by upstream's `login` event. */
export interface LoginAuthInfo {
  host: string;
  isProxy: boolean;
  port: number;
  realm: string;
  scheme: string;
}

export type LoginCallback = (username?: string, password?: string) => void;

export interface ProgressInfo {
  bytesPerSecond: number;
  delta: number;
  percent: number;
  total: number;
  transferred: number;
}

/**
 * A provider configuration for `setFeedURL` (upstream `AllPublishOptions` minus
 * the string form). Only `provider` is required; draw.io passes
 * `{ provider, repo, owner, channel? }` (`electron.js:2078-2083`). Other
 * providers' fields are accepted and ignored.
 */
export interface PublishConfiguration {
  readonly channel?: string | null;
  readonly [option: string]: unknown;
  readonly owner?: string | null;
  readonly provider: PublishProvider;
  readonly repo?: string | null;
  readonly url?: string | null;
}

/** The provider names electron-builder publishes to (`PublishProvider`). */
export type PublishProvider =
  | "github"
  | "gitlab"
  | "s3"
  | "spaces"
  | "generic"
  | "custom"
  | "snapStore"
  | "keygen"
  | "bitbucket";

export interface ReleaseNoteInfo {
  readonly note: string | null;
  readonly version: string;
}

export interface UpdateCheckResult {
  readonly downloadPromise?: Promise<Array<string>> | null;
  readonly isUpdateAvailable: boolean;
  readonly updateInfo: UpdateInfo;
  /** @deprecated */
  readonly versionInfo: UpdateInfo;
}

export interface UpdateDownloadedEvent extends UpdateInfo {
  downloadedFile: string;
}

export interface UpdateFileInfo {
  blockMapSize?: number;
  readonly isAdminRightsRequired?: boolean;
  readonly sha512: string;
  size?: number;
  url: string;
}

export interface UpdateInfo {
  readonly files: Array<UpdateFileInfo>;
  readonly minimumSystemVersion?: string;
  /** @deprecated */
  readonly path: string;
  releaseDate: string;
  releaseName?: string | null;
  releaseNotes?: string | Array<ReleaseNoteInfo> | null;
  /** @deprecated */
  readonly sha512: string;
  readonly stagingPercentage?: number;
  readonly version: string;
}

export type UpdaterEvent = keyof AppUpdaterEventMap;
