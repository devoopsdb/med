import { cleanup, render, screen } from "@testing-library/svelte";
import { tick } from "svelte";
import { afterEach, describe, expect, it } from "vitest";
import AppVersion from "./AppVersion.svelte";
import { APP_VERSION } from "../version";
import { setLocale } from "../i18n/index.svelte";

describe("AppVersion", () => {
  afterEach(cleanup);

  it("показывает номер версии из package.json", () => {
    render(AppVersion);

    expect(APP_VERSION).toMatch(/^\d+\.\d+\.\d+$/);
    expect(screen.getByText(`v${APP_VERSION}`).textContent).toBe(
      `v${APP_VERSION}`,
    );
  });

  it("не является элементом управления", () => {
    render(AppVersion);

    const label = screen.getByText(`v${APP_VERSION}`);

    expect(label.tagName).toBe("SPAN");
    expect(label.hasAttribute("tabindex")).toBe(false);
    expect(label.hasAttribute("role")).toBe(false);
    expect(label.closest("button")).toBeNull();
  });

  it("не меняется при переключении языка", async () => {
    setLocale("az");
    render(AppVersion);
    const initial = screen.getByText(`v${APP_VERSION}`).textContent;

    setLocale("en");
    await tick();

    expect(screen.getByText(`v${APP_VERSION}`).textContent).toBe(initial);
  });
});
