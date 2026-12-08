import React from "react";
import { act, render } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { interpolate, setLocale, t, getLocale, useT } from "../../i18n";
import { zhCN } from "../../i18n/zh-CN";
import { glossaryText } from "../../i18n/glossary";

describe("i18n", () => {
  beforeEach(() => {
    window.localStorage.clear();
    setLocale("zh-CN");
  });

  afterEach(() => {
    setLocale("zh-CN");
    window.localStorage.clear();
    vi.restoreAllMocks();
  });

  it("interpolates placeholders and keeps unknown ones intact", () => {
    expect(interpolate("值 {value} {unit}", { value: 12.5, unit: "mm" })).toBe("值 12.5 mm");
    expect(interpolate("{missing}")).toBe("{missing}");
  });

  it("translates zh-CN by default and switches to en with html lang sync", () => {
    expect(getLocale()).toBe("zh-CN");
    expect(document.documentElement.lang).toBe("zh-CN");
    expect(t("common.cancel")).toBe("取消");

    setLocale("en");
    expect(t("common.cancel")).toBe("Cancel");
    expect(document.documentElement.lang).toBe("en");
    expect(window.localStorage.getItem("aether.locale")).toBe("en");
  });

  it("falls back to English (with a DEV warning) when a key is missing", () => {
    const warn = vi.spyOn(console, "warn").mockImplementation(() => undefined);
    const dictionary = zhCN as unknown as Record<string, string>;
    const original = dictionary["common.ok"];
    delete dictionary["common.ok"];
    try {
      expect(t("common.ok")).toBe("OK");
      expect(warn).toHaveBeenCalled();
      expect(String(warn.mock.calls[0]?.[0])).toContain("common.ok");
    } finally {
      dictionary["common.ok"] = original;
    }
  });

  it("never throws for a completely unknown key and returns the key itself", () => {
    const warn = vi.spyOn(console, "warn").mockImplementation(() => undefined);
    expect(t("does.not.exist")).toBe("does.not.exist");
    expect(warn).toHaveBeenCalled();
  });

  it("localises glossary terms without touching the dictionaries", () => {
    expect(glossaryText("fillet", "zh-CN")?.term).toBe("圆角");
    expect(glossaryText("fillet", "en")?.term).toBe("Fillet");
    expect(glossaryText("nope", "en")).toBeNull();
  });

  it("re-renders subscribers when the locale changes", () => {
    function Label() {
      const translate = useT();
      return <span data-testid="label">{translate("common.cancel")}</span>;
    }
    const { getByTestId } = render(<Label />);
    expect(getByTestId("label").textContent).toBe("取消");
    act(() => setLocale("en"));
    expect(getByTestId("label").textContent).toBe("Cancel");
  });
});
