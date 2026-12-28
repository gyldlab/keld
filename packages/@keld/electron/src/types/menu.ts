import type { BrowserWindow } from "../browser-window.ts";
import type { Menu, MenuItem } from "../menu.ts";

export type MenuItemClick = (
  item: MenuItem,
  window: BrowserWindow | undefined,
  event: unknown,
) => void;

/** The deliberately bounded macOS first-proof construction grammar. */
export interface MenuItemConstructorOptions {
  readonly checked?: boolean;
  readonly click?: MenuItemClick;
  readonly enabled?: boolean;
  readonly label?: string;
  readonly role?: string;
  readonly submenu?: readonly (MenuItemConstructorOptions | MenuItem)[] | Menu;
  readonly type?: MenuItemType;
}

export type MenuItemType = "normal" | "separator" | "submenu" | "checkbox";
