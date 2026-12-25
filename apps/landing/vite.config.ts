import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { defineConfig } from "vite";

const { version } = JSON.parse(
  readFileSync(new URL("./package.json", import.meta.url), "utf8"),
) as { version: string };

export default defineConfig({
  appType: "mpa",
  base: "./",
  publicDir: fileURLToPath(new URL("../../assets", import.meta.url)),
  html: {
    additionalAssetSources: {
      a: {
        srcAttributes: ["href"],
        filter: ({ attributes }) => "data-screenshot" in attributes,
      },
    },
  },
  plugins: [
    {
      name: "landing-release-version",
      transformIndexHtml(html) {
        return html.replaceAll("__DRAGABYTE_VERSION__", version);
      },
    },
    {
      name: "landing-analytics",
      transformIndexHtml: (_html, { path }) => [
        {
          tag: "script",
          attrs: {
            defer: true,
            src: "/mimorii/script.js",
            "data-site": "mim_site_6JtB1OMCGbduLu-G",
            "data-consent": "ask",
            "data-name": "Dragabyte",
            "data-privacy": path.startsWith("/de/") ? "/de/privacy/" : "/privacy/",
          },
        },
      ],
    },
    {
      name: "landing-security-txt",
      generateBundle() {
        const expires = new Date(Date.now() + 365 * 24 * 60 * 60 * 1000);
        this.emitFile({
          type: "asset",
          fileName: ".well-known/security.txt",
          source: [
            "Contact: mailto:security@pureportal.io",
            `Expires: ${expires.toISOString()}`,
            "Preferred-Languages: de, en",
            "Policy: https://account.pureportal.io/legal/security",
            "Canonical: https://dragabyte.app/.well-known/security.txt",
            "",
          ].join("\n"),
        });
      },
    },
  ],
  build: {
    rolldownOptions: {
      input: {
        home: fileURLToPath(new URL("./index.html", import.meta.url)),
        imprint: fileURLToPath(
          new URL("./imprint/index.html", import.meta.url),
        ),
        privacy: fileURLToPath(
          new URL("./privacy/index.html", import.meta.url),
        ),
        "de-home": fileURLToPath(new URL("./de/index.html", import.meta.url)),
        "de-imprint": fileURLToPath(
          new URL("./de/imprint/index.html", import.meta.url),
        ),
        "de-privacy": fileURLToPath(
          new URL("./de/privacy/index.html", import.meta.url),
        ),
      },
    },
  },
  server: {
    host: "127.0.0.1",
    port: 5174,
    strictPort: true,
  },
  preview: {
    host: "127.0.0.1",
    port: 4174,
    strictPort: true,
  },
});
