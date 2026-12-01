import { cleanup } from "@testing-library/react";
import { afterEach, vi } from "vitest";

// jest-dom is intentionally not used: assertions stay framework-native, but DOM
// cleanup and global stubs must be reset between jsdom tests.
afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
  vi.unstubAllEnvs();
});
