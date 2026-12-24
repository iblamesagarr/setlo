import { expect, test } from "@playwright/test";

test.describe("Setlo shell smoke tests", () => {
  test("renders welcome studio, command palette, preferences, and KaTeX equation builder", async ({
    page,
  }) => {
    await page.goto("/");

    await expect(page.getByText("Setlo", { exact: true }).first()).toBeVisible();
    await expect(page.getByRole("heading", { name: /Typeset without the guesswork/i })).toBeVisible();
    await expect(page.getByRole("button", { name: /Open Folder/i }).first()).toBeVisible();
    await expect(page.getByRole("button", { name: /Open \.zip/i })).toBeVisible();

    // Command palette opens via Ctrl+Shift+P
    await page.keyboard.press("Control+Shift+P");
    await expect(page.getByRole("dialog", { name: "Command palette" })).toBeVisible();
    await page.keyboard.press("Escape");

    // Preferences modal opens cleanly
    await page.getByRole("button", { name: "Open preferences" }).click();
    await expect(page.getByRole("dialog", { name: "Editor preferences" })).toBeVisible();
    await page.getByRole("button", { name: "Close preferences" }).click();

    // Equation builder renders real KaTeX markup
    await page.getByRole("button", { name: "Insert" }).click();
    await page.getByRole("tab", { name: "Equation Builder" }).click();
    await expect(page.locator(".katex")).toBeVisible();
    await page.getByRole("button", { name: "Close builder" }).click();

    // Table builder renders interactive grid cells
    await page.getByRole("button", { name: "Insert" }).click();
    await page.getByRole("tab", { name: "Table Builder" }).click();
    await expect(page.getByLabel("Row 1 Column 1")).toHaveValue("Metric");
  });

  test("toggles dark Obsidian Glass theme cleanly", async ({ page }) => {
    await page.goto("/");
    const root = page.locator("html");
    await expect(root).toHaveAttribute("data-theme", "light");
    await page.getByRole("button", { name: "Toggle theme" }).click();
    await expect(root).toHaveAttribute("data-theme", "dark");
  });
});
