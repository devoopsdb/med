import { afterEach, describe, expect, it, vi } from "vitest";
import { computeFloatingPosition, floating, type FloatingRect } from "./floating";

function rect(partial: Partial<FloatingRect>): FloatingRect {
  return {
    top: 0,
    bottom: 0,
    left: 0,
    width: 100,
    height: 30,
    ...partial,
  };
}

const viewport = { width: 1024, height: 768 };

describe("computeFloatingPosition", () => {
  it("размещает попап снизу от поля", () => {
    const anchor = rect({ top: 100, bottom: 130, left: 50, width: 200 });
    const position = computeFloatingPosition(
      anchor,
      { width: 300, height: 150 },
      viewport,
      { gap: 4, maxHeight: 260, matchWidth: true },
    );

    expect(position).toEqual({
      placement: "bottom",
      top: 134,
      left: 50,
      width: 200,
      maxHeight: 260,
    });
  });

  it("переворачивает попап вверх, когда снизу не хватает места", () => {
    const anchor = rect({ top: 650, bottom: 680, left: 50, width: 200 });
    const position = computeFloatingPosition(
      anchor,
      { width: 300, height: 250 },
      viewport,
      { gap: 8, maxHeight: 260 },
    );

    expect(position.placement).toBe("top");
    expect(position.top).toBe(392);
    expect(position.maxHeight).toBe(260);
  });

  it("ограничивает высоту доступным местом", () => {
    const anchor = rect({ top: 50, bottom: 80, left: 50, width: 200 });
    const position = computeFloatingPosition(
      anchor,
      { width: 300, height: 300 },
      { width: 1024, height: 220 },
      { gap: 8, maxHeight: 260 },
    );

    expect(position.placement).toBe("bottom");
    expect(position.top).toBe(88);
    expect(position.maxHeight).toBe(124);
  });

  it("прижимает попап к левому и правому краю окна", () => {
    const popup = { width: 300, height: 100 };
    const options = { gap: 4, matchWidth: false };

    const right = computeFloatingPosition(
      rect({ top: 100, bottom: 130, left: 950, width: 200 }),
      popup,
      viewport,
      options,
    );
    expect(right.left).toBe(716);
    expect(right.width).toBe(300);

    const left = computeFloatingPosition(
      rect({ top: 100, bottom: 130, left: -50, width: 200 }),
      popup,
      viewport,
      options,
    );
    expect(left.left).toBe(8);
  });

  it("повторяет ширину поля при matchWidth и не выходит за окно", () => {
    const anchor = rect({ top: 100, bottom: 130, left: 900, width: 200 });
    const position = computeFloatingPosition(
      anchor,
      { width: 300, height: 100 },
      viewport,
      { gap: 4, matchWidth: true },
    );

    expect(position.width).toBe(200);
    expect(position.left).toBe(816);
  });
});

describe("floating action", () => {
  afterEach(() => {
    document.body.innerHTML = "";
    vi.unstubAllGlobals();
  });

  function mockRect(element: HTMLElement, read: () => FloatingRect) {
    element.getBoundingClientRect = () => {
      const value = read();
      return {
        ...value,
        x: value.left,
        y: value.top,
        right: value.left + value.width,
        toJSON: () => value,
      } as DOMRect;
    };
  }

  it("выставляет фиксированную позицию и пересчитывает её при прокрутке", () => {
    vi.stubGlobal("requestAnimationFrame", (callback: FrameRequestCallback) => {
      callback(0);
      return 1;
    });
    vi.stubGlobal("cancelAnimationFrame", vi.fn());

    const anchor = document.createElement("div");
    const popup = document.createElement("div");
    document.body.append(anchor, popup);

    let anchorBox = rect({ top: 100, bottom: 130, left: 50, width: 200 });
    mockRect(anchor, () => anchorBox);
    mockRect(popup, () => rect({ top: 0, bottom: 200, left: 0, width: 200, height: 200 }));

    const action = floating(popup, {
      anchor,
      gap: 4,
      maxHeight: 260,
      matchWidth: true,
    });

    expect(popup.style.position).toBe("fixed");
    expect(popup.style.top).toBe("134px");
    expect(popup.style.left).toBe("50px");
    expect(popup.style.maxHeight).toBe("260px");
    expect(popup.style.width).toBe("200px");
    expect(popup.dataset.placement).toBe("bottom");

    anchorBox = rect({ top: 650, bottom: 680, left: 50, width: 200 });
    window.dispatchEvent(new Event("scroll"));

    expect(popup.style.top).toBe("446px");
    expect(popup.dataset.placement).toBe("top");

    action.destroy();
  });
});
