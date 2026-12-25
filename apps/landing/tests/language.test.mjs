import { test, expect, site } from "./fixtures.mjs";

const languageKey = "dragabyte.language";

test("German pages are fully localized and link to German legal pages", async ({ page, externalRequests }) => {
  await page.goto(`${site}/de/`);
  await expect(page.locator("html")).toHaveAttribute("lang", "de");
  await expect(page.getByRole("heading", { level: 1 })).toHaveText("Sehen Sie, wo Ihr Speicher bleibt.");
  await expect(page.locator(".download-link")).toHaveCount(5);
  const footer = page.getByRole("navigation", { name: "Fußzeilennavigation" });
  await expect(footer.getByRole("link", { name: "Nutzungsbedingungen" })).toHaveAttribute("href", "https://account.pureportal.io/legal/terms/dragabyte?lang=de");
  await expect(footer.getByRole("button", { name: "Datenschutz-Einstellungen" })).toBeVisible();
  await footer.getByRole("link", { name: "Impressum", exact: true }).click();
  await expect(page).toHaveURL(`${site}/de/imprint/`);
  await expect(page.getByRole("heading", { name: "Angaben nach § 5 DDG" })).toBeVisible();
  await page.getByRole("navigation", { name: "Fußzeilennavigation" }).getByRole("link", { name: "Datenschutz", exact: true }).click();
  await expect(page.getByRole("heading", { name: "Datenschutzerklärung", level: 1 })).toBeVisible();
  for (const link of await page.getByRole("navigation", { name: "Abschnitte der Datenschutzerklärung" }).getByRole("link").all()) {
    const target = await link.getAttribute("href");
    await expect(page.locator(`${target} h2`)).toHaveCount(1);
  }
  expect(externalRequests).toEqual([]);
});

test("English pages link to the English terms and switch language on request", async ({ page, externalRequests }) => {
  await page.goto(site);
  await expect(page.getByRole("navigation", { name: "Footer navigation" }).getByRole("link", { name: "Terms" }))
    .toHaveAttribute("href", "https://account.pureportal.io/legal/terms/dragabyte?lang=en");
  await page.getByRole("link", { name: "Deutsch" }).click();
  await expect(page).toHaveURL(`${site}/de/`);
  expect(await page.evaluate((key) => localStorage.getItem(key), languageKey)).toBe("de");
  await page.goto(`${site}/privacy/`);
  await expect(page).toHaveURL(`${site}/de/privacy/`);
  await page.getByRole("link", { name: "English" }).click();
  await expect(page).toHaveURL(`${site}/privacy/`);
  await page.goto(`${site}/de/imprint/`);
  await expect(page).toHaveURL(`${site}/imprint/`);
  expect(externalRequests).toEqual([]);
});

test.describe("with a German browser", () => {
  test.use({ locale: "de-DE" });
  test("the English entry page opens in German until English is chosen", async ({ page, externalRequests }) => {
    await page.goto(`${site}/#download`);
    await expect(page).toHaveURL(`${site}/de/#download`);
    await page.getByRole("link", { name: "English" }).click();
    await expect(page).toHaveURL(`${site}/`);
    await page.reload();
    await expect(page).toHaveURL(`${site}/`);
    await expect(page.locator("html")).toHaveAttribute("lang", "en");
    expect(externalRequests).toEqual([]);
  });
});
