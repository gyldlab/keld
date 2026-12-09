/**
 * Compile-only caller contract for GH565 AC7. The package typecheck includes
 * this file; no refusing member is executed by importing it.
 */
import { Menu, nativeImage, screen, shell } from "./index";

export function checkPlatformBindingTypes(): void {
  shell.readShortcutLink?.("example.lnk");
  const thumbnail: Promise<never> | undefined =
    nativeImage.createThumbnailFromPath?.("example.png", {
      width: 1,
      height: 1,
    });
  void thumbnail;
  if (typeof screen.screenToDipRect === "function") {
    screen.screenToDipRect(null, { x: 0, y: 0, width: 1, height: 1 });
  }
  Menu.sendActionToFirstResponder?.("copy:");
  // @ts-expect-error The shortcut method is absent on some platforms.
  shell.readShortcutLink("example.lnk");
  // @ts-expect-error The own static value is undefined outside macOS.
  Menu.sendActionToFirstResponder("copy:");
}
