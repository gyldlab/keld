/**
 * Compile-only caller contract for GH565 AC7. The package typecheck includes
 * this file; no refusing member is executed by importing it.
 */
import { Menu, nativeImage, type nativeTheme, screen, shell } from "./index";

type Equal<A, B> =
  (<T>() => T extends A ? 1 : 2) extends <T>() => T extends B ? 1 : 2
    ? true
    : false;
type Assert<T extends true> = T;
type OptionalMethod = ((...args: unknown[]) => never) | undefined;
type OptionalPromise = ((...args: unknown[]) => Promise<never>) | undefined;

type ShortcutContract = Assert<
  Equal<typeof shell.readShortcutLink, OptionalMethod>
>;
type ScreenContract = Assert<
  Equal<typeof screen.screenToDipRect, OptionalMethod>
>;
type ScreenPointContract = Assert<
  Equal<typeof screen.screenToDipPoint, OptionalMethod>
>;
type ThumbnailContract = Assert<
  Equal<typeof nativeImage.createThumbnailFromPath, OptionalPromise>
>;
type MenuContract = Assert<
  Equal<typeof Menu.sendActionToFirstResponder, OptionalMethod>
>;
type ThemeContract = Assert<
  Equal<
    Pick<typeof nativeTheme, "themeSource">,
    { readonly themeSource: never }
  >
>;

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
