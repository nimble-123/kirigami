// Renders og.html to docs/assets/social-preview.png at 1280x640, the link
// preview of the website. Run from the repository root after changing it:
//   node site/og/render.cjs
// Needs Playwright with Chromium.
const { chromium } = require("playwright");
const path = require("node:path");

(async () => {
  const page = path.join(__dirname, "og.html");
  const out = path.join(__dirname, "../../docs/assets/social-preview.png");
  const browser = await chromium.launch();
  const tab = await browser.newPage({ viewport: { width: 1280, height: 640 } });
  await tab.goto(`file://${page}`);
  await tab.evaluate(() => document.fonts.ready);
  await tab.screenshot({ path: out });
  await browser.close();
  console.log(`wrote ${out}`);
})();
