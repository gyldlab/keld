// At runtime the "electron" alias resolves to this package.
declare module "electron" {
  export const app: typeof import("../src/index.ts").app;
}
