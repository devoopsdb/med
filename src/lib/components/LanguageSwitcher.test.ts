import { cleanup, fireEvent, render, screen } from "@testing-library/svelte";
import { afterEach, beforeEach, describe, expect, it } from "vitest";
import LanguageSwitcher from "./LanguageSwitcher.svelte";
import { getLocale, setLocale } from "../i18n/index.svelte";

describe("LanguageSwitcher", () => {
  afterEach(cleanup);
  beforeEach(() => setLocale("ru"));

  it("показывает три сегмента и отмечает выбранный", () => {
    render(LanguageSwitcher);

    const radios = screen.getAllByRole("radio");
    expect(radios).toHaveLength(3);

    const azerbaijani = screen.getByRole("radio", { name: "Азербайджанский язык" });
    const russian = screen.getByRole("radio", { name: "Русский язык" });
    const english = screen.getByRole("radio", { name: "Английский язык" });

    expect(russian.getAttribute("aria-checked")).toBe("true");
    expect(azerbaijani.getAttribute("aria-checked")).toBe("false");
    expect(english.getAttribute("aria-checked")).toBe("false");
  });

  it("переключает язык по клику", async () => {
    render(LanguageSwitcher);

    await fireEvent.click(screen.getByRole("radio", { name: "Английский язык" }));

    expect(getLocale()).toBe("en");
    expect(
      screen
        .getByRole("radio", { name: "English" })
        .getAttribute("aria-checked"),
    ).toBe("true");
  });

  it("переключает язык стрелками", async () => {
    render(LanguageSwitcher);

    const russian = screen.getByRole("radio", { name: "Русский язык" });
    await fireEvent.keyDown(russian, { key: "ArrowRight" });
    expect(getLocale()).toBe("en");

    await fireEvent.keyDown(document.activeElement ?? russian, { key: "ArrowLeft" });
    expect(getLocale()).toBe("ru");
  });
});
