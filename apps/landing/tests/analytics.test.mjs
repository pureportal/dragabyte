import { test, expect, site, assetResponse } from "./fixtures.mjs";

for (const [language, label] of [["", "Privacy settings"], ["/de", "Datenschutz-Einstellungen"]]) {
  for (const route of ["/", "/imprint/", "/privacy/"]) {
    test(`${language}${route} asks before measuring and offers the settings`, async ({ page, externalRequests }) => {
      await page.goto(`${site}${language}${route}`);
      const script = page.locator("script[data-site]");
      await expect(script).toHaveAttribute("src", "/mimorii/script.js");
      await expect(script).toHaveAttribute("data-consent", "ask");
      await expect(script).toHaveAttribute("data-privacy", `${language}/privacy/`);
      await expect(page.locator("footer").getByRole("button", { name: label, exact: true })).toBeVisible();
      expect(externalRequests).toEqual([]);
    });
  }
}

test("downloads work without JavaScript", async ({ browser }) => {
  const context = await browser.newContext({ javaScriptEnabled: false });
  const page = await context.newPage();
  await page.route(`${site}/**`, async (route) => {
    await route.fulfill(await assetResponse(route.request().url()));
  });
  await page.goto(site);
  await expect(page.locator(".download-link")).toHaveCount(5);
  await expect(page.getByRole("button", { name: "Privacy settings" })).toHaveCount(0);
  await context.close();
});
