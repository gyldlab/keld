/** The approved first-window event vocabulary (GH531 §4.f). */
export interface BrowserWindowEventMap {
  blur: [];
  close: [event: CloseEvent];
  closed: [];
  "enter-full-screen": [];
  focus: [];
  "leave-full-screen": [];
  maximize: [];
  move: [];
  resize: [];
  unmaximize: [];
}

export interface BrowserWindowOptions {
  backgroundColor?: string;
  height?: number;
  icon?: string;
  readonly [unknownField: string]: unknown;
  webPreferences?: WebPreferences;
  width?: number;
  x?: number;
  y?: number;
}

/** A cancellable Host close request; consumers may veto, never forge its state. */
export interface CloseEvent {
  readonly defaultPrevented: boolean;
  preventDefault(): void;
}

/** Parts of the file URL, passed to `url.format()` as in Electron. */
export interface LoadFileOptions {
  hash?: string;
  query?: Record<string, string>;
  search?: string;
}

/** Public content lifetime surface; the Host alone owns native release. */
export interface WebContents {
  /** Last actual native committed URL; empty before the first committed document. */
  getURL(): string;
  isDestroyed(): boolean;
  loadFile(filePath: string, options?: LoadFileOptions): Promise<void>;
  off<K extends keyof WebContentsEventMap>(
    event: K,
    listener: (...args: WebContentsEventMap[K]) => void,
  ): this;
  on<K extends keyof WebContentsEventMap>(
    event: K,
    listener: (...args: WebContentsEventMap[K]) => void,
  ): this;
  once<K extends keyof WebContentsEventMap>(
    event: K,
    listener: (...args: WebContentsEventMap[K]) => void,
  ): this;
  reload(): void;
  send(channel: string, ...args: unknown[]): void;
}

/** The single Host-created content view's first-window events. */
export interface WebContentsEventMap {
  destroyed: [];
  "did-finish-load": [];
}

/** Known draw.io preferences; other fields are reported, never made authoritative. */
export interface WebPreferences {
  additionalArguments?: readonly string[];
  allowRunningInsecureContent?: boolean;
  contextIsolation?: boolean;
  disableBlinkFeatures?: string;
  nodeIntegration?: boolean;
  nodeIntegrationInSubFrames?: boolean;
  nodeIntegrationInWorker?: boolean;
  preload?: string;
  spellcheck?: boolean;
  readonly [unknownField: string]: unknown;
  webSecurity?: boolean;
  webviewTag?: boolean;
}
