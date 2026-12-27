// Automated DS-15 touch-target audit for phone screens (DRIFT-093, DRIFT-129).
// Analogous to `textProblems`: checks every visible interactive control at phone width against 44 px
// (excluding inline prose links inside paragraphs or list items, and hidden/disabled controls).

import type { Page } from "@playwright/test";

export async function touchTargetProblems(
  page: Page,
  { minPx = 44, scope = "body" }: { minPx?: number; scope?: string } = {},
): Promise<string[]> {
  return page.evaluate(
    ({ min, rootSelector }) => {
      const root = document.querySelector(rootSelector) ?? document.body;
      const selector =
        'button, a[href], [role="radio"], [role="menuitem"], [role="switch"], input:not([type="hidden"]), select';
      const problems: string[] = [];
      for (const element of root.querySelectorAll<HTMLElement>(selector)) {
        if (element.getAttribute("aria-hidden") === "true") continue;
        // Skip visually hidden sr-only inputs paired with a full-sized label wrapper.
        if (element.classList.contains("sr-only")) continue;
        // Skip inline prose links inside paragraphs.
        if (element.tagName === "A" && element.closest("p")) continue;
        const style = getComputedStyle(element);
        if (style.display === "none" || style.visibility === "hidden" || style.opacity === "0")
          continue;
        const rect = element.getBoundingClientRect();
        if (rect.width === 0 || rect.height === 0) continue;
        // A checkbox or radio wrapped in a <label> inherits the label's touch area.
        const label =
          element.tagName === "INPUT" &&
          (element.getAttribute("type") === "checkbox" || element.getAttribute("type") === "radio")
            ? element.closest("label")
            : null;
        const box = label ? label.getBoundingClientRect() : rect;
        // Account for ::before hit-area expansions (e.g. Switch's max-md:before:-inset-3).
        const before = getComputedStyle(element, "::before");
        const expanded =
          before.content !== "none" &&
          before.position === "absolute" &&
          before.pointerEvents !== "none";
        const width = expanded
          ? Math.max(box.width, Number.parseFloat(before.width) || 0)
          : box.width;
        const height = expanded
          ? Math.max(box.height, Number.parseFloat(before.height) || 0)
          : box.height;
        if (width < min - 0.5 || height < min - 0.5) {
          const name =
            element.getAttribute("aria-label") ||
            element.textContent?.trim().slice(0, 40) ||
            element.tagName.toLowerCase();
          problems.push(`${name}: ${Math.round(width)}x${Math.round(height)} < ${min}px`);
        }
      }
      return problems;
    },
    { min: minPx, rootSelector: scope },
  );
}
