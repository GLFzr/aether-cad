import { beforeEach, describe, expect, it, vi } from "vitest";

import {
  FOCUS_HIGHLIGHT_MS,
  clearSpanFocus,
  focusSpan,
  getCursorLine,
  getSpanFocus,
  publishCursorLine,
  resetSpanLinkForTests,
  subscribeCursorLine,
  subscribeSpanFocus,
} from "./spanLink";

beforeEach(() => {
  resetSpanLinkForTests();
});

describe("spanLink · focus channel (tree → editor / viewport)", () => {
  it("emits normalized spans with a fresh nonce per request", () => {
    const listener = vi.fn();
    subscribeSpanFocus(listener);

    focusSpan({ startLine: 4, endLine: 2 });
    focusSpan({ startLine: 7 });

    expect(listener).toHaveBeenCalledTimes(2);
    expect(listener.mock.calls[0]?.[0].span).toEqual({ startLine: 4, endLine: 4 });
    expect(listener.mock.calls[1]?.[0].span).toEqual({ startLine: 7, endLine: 7 });
    const firstNonce = listener.mock.calls[0]?.[0].nonce as number;
    const secondNonce = listener.mock.calls[1]?.[0].nonce as number;
    expect(secondNonce).toBeGreaterThan(firstNonce);
    expect(getSpanFocus()?.span.startLine).toBe(7);
  });

  it("clamps invalid lines and keeps byte/column fields", () => {
    focusSpan({ startLine: 0, startByte: 10, endByte: 20, startCol: 2 });
    expect(getSpanFocus()?.span).toEqual({
      startLine: 1,
      endLine: 1,
      startCol: 2,
      startByte: 10,
      endByte: 20,
    });
  });

  it("stops notifying after unsubscribe and supports clear", () => {
    const listener = vi.fn();
    const unsubscribe = subscribeSpanFocus(listener);
    focusSpan({ startLine: 2 });
    unsubscribe();
    focusSpan({ startLine: 3 });
    expect(listener).toHaveBeenCalledTimes(1);
    clearSpanFocus();
    expect(getSpanFocus()).toBeNull();
  });

  it("isolates a throwing subscriber from the others", () => {
    const warn = vi.spyOn(console, "warn").mockImplementation(() => undefined);
    const failure = vi.fn(() => {
      throw new Error("broken consumer");
    });
    const healthy = vi.fn();
    subscribeSpanFocus(failure);
    subscribeSpanFocus(healthy);
    focusSpan({ startLine: 5 });
    expect(healthy).toHaveBeenCalledTimes(1);
    warn.mockRestore();
  });

  it("exposes the 1.5 s highlight contract", () => {
    expect(FOCUS_HIGHLIGHT_MS).toBe(1500);
  });
});

describe("spanLink · cursor channel (editor → tree)", () => {
  it("publishes distinct caret lines only", () => {
    const listener = vi.fn();
    subscribeCursorLine(listener);

    publishCursorLine(4);
    publishCursorLine(4);
    publishCursorLine(null);
    publishCursorLine(0);

    expect(listener.mock.calls.map((call) => call[0])).toEqual([4, null, 1]);
    expect(getCursorLine()).toBe(1);
  });

  it("stops notifying after unsubscribe", () => {
    const listener = vi.fn();
    const unsubscribe = subscribeCursorLine(listener);
    publishCursorLine(2);
    unsubscribe();
    publishCursorLine(3);
    expect(listener).toHaveBeenCalledTimes(1);
  });
});
