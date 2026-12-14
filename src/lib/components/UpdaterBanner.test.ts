import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/svelte";
import { afterEach, describe, expect, it, vi } from "vitest";

const { check, download, install, relaunch, backupDatabase } = vi.hoisted(() => ({
  check: vi.fn(),
  download: vi.fn(),
  install: vi.fn(),
  relaunch: vi.fn(),
  backupDatabase: vi.fn(),
}));

vi.mock("@tauri-apps/api/core", () => ({ isTauri: () => true }));
vi.mock("@tauri-apps/plugin-updater", () => ({ check }));
vi.mock("@tauri-apps/plugin-process", () => ({ relaunch }));
vi.mock("../api", () => ({ backupDatabase }));

import UpdaterBanner from "./UpdaterBanner.svelte";

/** Кнопка установки на русском — как и остальные сьюты (`test-setup.ts`). */
const INSTALL_LABEL = "Перезапустить и обновить";

function renderBanner() {
  const onToast = vi.fn();
  render(UpdaterBanner, { props: { onToast } });
  return { onToast };
}

function fakeUpdate() {
  return { version: "1.1.0", download, install };
}

describe("UpdaterBanner", () => {
  afterEach(() => {
    cleanup();
    vi.clearAllMocks();
  });

  it("ничего не показывает, когда обновлений нет", async () => {
    check.mockResolvedValue(null);

    const { onToast } = renderBanner();

    await waitFor(() => expect(check).toHaveBeenCalled());
    expect(screen.queryByRole("region")).toBeNull();
    expect(onToast).not.toHaveBeenCalled();
  });

  it("делает копию базы до установки и перезапускает приложение", async () => {
    check.mockResolvedValue(fakeUpdate());
    download.mockResolvedValue(undefined);
    backupDatabase.mockResolvedValue("/data/medlog.backup-2026-12-14.db");
    install.mockResolvedValue(undefined);
    relaunch.mockResolvedValue(undefined);

    const { onToast } = renderBanner();

    await fireEvent.click(await screen.findByRole("button", { name: INSTALL_LABEL }));

    await waitFor(() => expect(install).toHaveBeenCalledTimes(1));
    expect(backupDatabase).toHaveBeenCalledTimes(1);
    expect(backupDatabase.mock.invocationCallOrder[0]).toBeLessThan(
      install.mock.invocationCallOrder[0],
    );
    expect(relaunch).toHaveBeenCalledTimes(1);
    expect(onToast).toHaveBeenCalledWith(expect.stringContaining("/data/"), "success");
  });

  it("не ставит обновление, если копия базы не удалась", async () => {
    check.mockResolvedValue(fakeUpdate());
    download.mockResolvedValue(undefined);
    backupDatabase.mockRejectedValue("нет места на диске");
    install.mockResolvedValue(undefined);

    const { onToast } = renderBanner();

    await fireEvent.click(await screen.findByRole("button", { name: INSTALL_LABEL }));

    await waitFor(() =>
      expect(onToast).toHaveBeenCalledWith(
        expect.stringContaining("нет места на диске"),
        "error",
      ),
    );
    expect(install).not.toHaveBeenCalled();
    expect(relaunch).not.toHaveBeenCalled();
  });
});
