export type MessageBoxOptions = Readonly<{
  buttons?: readonly string[];
  cancelId?: number;
  checkboxChecked?: boolean;
  checkboxLabel?: string;
  defaultId?: number;
  detail?: string;
  message: string;
  noLink?: boolean;
  normalizeAccessKeys?: boolean;
  title?: string;
  type?: "none" | "info" | "error" | "question" | "warning";
}>;

/** The native button index and checkbox state reported by AppKit, not a
 * guessed `defaultId` or a fabricated Cancel selection. */
export interface MessageBoxResult {
  checkboxChecked: boolean;
  response: number;
}

/** Only the approved first-proof Open grammar. Unsupported source keys are
 * rejected at runtime even when a JS caller supplies `undefined`. */
export type OpenDialogOptions = Readonly<{
  defaultPath?: string;
  filters?: readonly Readonly<{
    extensions: readonly string[];
    name: string;
  }>[];
  properties?: readonly ("openFile" | "openDirectory" | "multiSelections")[];
  securityScopedBookmarks?: false;
}>;

export interface OpenDialogResult {
  canceled: boolean;
  filePaths: string[];
}

export type SaveDialogOptions = Readonly<{
  defaultPath?: string;
  filters?: readonly Readonly<{
    extensions: readonly string[];
    name: string;
  }>[];
  securityScopedBookmarks?: false;
}>;

export interface SaveDialogResult {
  canceled: boolean;
  filePath: string;
}
