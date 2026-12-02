import { fileURLToPath } from "node:url";
import { defineConfig } from "vitest/config";
import react from "@vitejs/plugin-react";

/**
 * Production builds must not ship the offline mock provider: it is fabricated
 * geometry, `MOCK_*` export filenames and a whole aerospace-valve scenario. The
 * only import of it is the dynamic `import()` in `store/cadStore.ts`, gated behind
 * the `VITE_USE_MOCK === "1"` build-time constant.
 *
 * As a hard guarantee — independent of bundler tree-shaking — this alias points
 * that module at a tiny stub that throws if it is ever reached. Vitest runs with
 * `mode === "test"`, so tests and dev keep the real provider.
 */
const mockProviderStubModule = fileURLToPath(
  new URL("./src/providers/aerospaceValveMockProvider.stub.ts", import.meta.url)
);

/** Matches the exact dynamic-import specifier used by `store/cadStore.ts`. */
const MOCK_PROVIDER_SPECIFIER = /^\.\.\/providers\/aerospaceValveMockProvider$/;

export default defineConfig(({ command, mode }) => {
  const isProductionBuild = command === "build" && mode === "production";

  return {
    plugins: [react()],
    resolve: {
      alias: isProductionBuild
        ? [{ find: MOCK_PROVIDER_SPECIFIER, replacement: mockProviderStubModule }]
        : [],
    },
    test: {
      environment: "jsdom",
      include: ["src/**/*.test.{ts,tsx}"],
      setupFiles: ["./src/test/setup.ts"],
      restoreMocks: true,
    },
    build: {
      outDir: "dist",
    },
  };
});
