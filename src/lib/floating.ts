export interface FloatingRect {
  top: number;
  bottom: number;
  left: number;
  width: number;
  height: number;
}

export interface FloatingOptions {
  gap?: number;
  margin?: number;
  maxHeight?: number;
  matchWidth?: boolean;
}

export interface FloatingPosition {
  placement: "bottom" | "top";
  top: number;
  left: number;
  width: number;
  maxHeight: number;
}

/**
 * Позиция всплывающего элемента относительно якоря в координатах окна.
 * `position: fixed` выводит попап из-под обрезки `overflow` модального окна.
 */
export function computeFloatingPosition(
  anchor: FloatingRect,
  popup: { width: number; height: number },
  viewport: { width: number; height: number },
  options: FloatingOptions = {},
): FloatingPosition {
  const gap = options.gap ?? 8;
  const margin = options.margin ?? 8;
  const maxHeightOption = options.maxHeight ?? Number.POSITIVE_INFINITY;

  const availableBelow = Math.max(0, viewport.height - anchor.bottom - gap - margin);
  const availableAbove = Math.max(0, anchor.top - gap - margin);
  const placement: "bottom" | "top" =
    popup.height > availableBelow && availableAbove > availableBelow
      ? "top"
      : "bottom";
  const available = placement === "top" ? availableAbove : availableBelow;
  const maxHeight = Math.max(0, Math.min(maxHeightOption, available));
  const effectiveHeight = Math.min(popup.height, maxHeight);
  const top =
    placement === "top" ? anchor.top - gap - effectiveHeight : anchor.bottom + gap;

  const maxWidth = Math.max(0, viewport.width - margin * 2);
  const width = options.matchWidth ? Math.min(anchor.width, maxWidth) : popup.width;
  const maxLeft = Math.max(margin, viewport.width - margin - width);
  const left = Math.min(Math.max(anchor.left, margin), maxLeft);

  return { placement, top, left, width, maxHeight };
}

export interface FloatingParams extends FloatingOptions {
  anchor: HTMLElement | null | undefined;
}

/** Действие для попапа: держит его привязанным к полю при прокрутке и ресайзе. */
export function floating(node: HTMLElement, initial: FloatingParams) {
  let params = initial;
  let frame: number | undefined;
  let observer: ResizeObserver | undefined;

  function apply() {
    const anchor = params.anchor;
    if (!anchor) return;

    const anchorRect = anchor.getBoundingClientRect();
    const popupRect = node.getBoundingClientRect();
    const naturalHeight =
      node.scrollHeight > popupRect.height ? node.scrollHeight : popupRect.height;
    const position = computeFloatingPosition(
      anchorRect,
      { width: popupRect.width, height: naturalHeight },
      { width: window.innerWidth, height: window.innerHeight },
      params,
    );

    node.style.position = "fixed";
    node.style.left = `${position.left}px`;
    node.style.top = `${position.top}px`;
    node.style.maxHeight = `${position.maxHeight}px`;
    if (params.matchWidth) {
      node.style.width = `${position.width}px`;
    }
    node.dataset.placement = position.placement;
  }

  function schedule() {
    if (typeof requestAnimationFrame !== "function") {
      apply();
      return;
    }
    if (frame !== undefined) cancelAnimationFrame(frame);
    frame = requestAnimationFrame(() => {
      frame = undefined;
      apply();
    });
  }

  const onReflow = () => schedule();

  apply();
  window.addEventListener("resize", onReflow);
  window.addEventListener("scroll", onReflow, true);
  if (typeof ResizeObserver !== "undefined") {
    observer = new ResizeObserver(onReflow);
    observer.observe(node);
  }

  return {
    update(next: FloatingParams) {
      params = next;
      schedule();
    },
    destroy() {
      if (frame !== undefined && typeof cancelAnimationFrame === "function") {
        cancelAnimationFrame(frame);
      }
      window.removeEventListener("resize", onReflow);
      window.removeEventListener("scroll", onReflow, true);
      observer?.disconnect();
      delete node.dataset.placement;
    },
  };
}
