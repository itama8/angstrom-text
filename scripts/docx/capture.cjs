// Exercise the running release with the same Chromium print CSS as Print.
const { chromium } = require("playwright-core");
const path = require("node:path");

(async () => {
  const [url, dir, smoke] = process.argv.slice(2);
  const browser = await chromium.launch({
    executablePath: process.env.CHROMIUM || "/bin/chromium",
    args: ["--no-sandbox"],
  });
  try {
    const page = await browser.newPage();
    page.on("pageerror", error => console.error(error));
    page.on("console", message => {
      if (message.type() === "error") console.error(message.text());
    });
    await page.goto(url, { waitUntil: "domcontentloaded" });
    await page.waitForSelector("#sheets .sheet");
    await page.evaluate(() => document.fonts.ready);
    await page.pdf({ path: path.join(dir, "print.pdf"), preferCSSPageSize: true, printBackground: true });
    if (smoke) {
      await page.getByRole("button", { name: "Save as…" }).click();
      const [download] = await Promise.all([
        page.waitForEvent("download", { timeout: 15000 }),
        page.getByRole("menuitem", { name: "Word document (.docx)" }).click(),
      ]);
      await download.saveAs(path.join(dir, "browser.docx"));
      console.log(await page.locator("#export-status").textContent());
    }
  } finally {
    await browser.close();
  }
})().catch(error => { console.error(error); process.exitCode = 1; });
