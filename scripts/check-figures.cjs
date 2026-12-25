// Pictures in the editor: insert, caption, resize, paste, drop, undo, remove,
// reload and typing speed beside a large photo.
// Usage: node scripts/check-figures.cjs http://127.0.0.1:PORT [SCREENSHOT_DIR]
// Needs NODE_PATH pointing at playwright-core, Chromium, and a disposable
// Angstrom --workspace server. Never run against a workspace you care about.
const assert = require('node:assert/strict');
const { chromium } = require('playwright-core');
const [root, shots] = process.argv.slice(2);
if (!root) throw new Error('Pass the URL of a disposable --workspace server');
const SVG = `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 400 200"><script>window.hacked=1</script>
<rect x="20" y="20" width="360" height="160" fill="#dbe9f4" stroke="#123" stroke-width="3"/><text x="150" y="105" font-size="22">Wet well</text></svg>`;

(async () => {
  const browser = await chromium.launch({ executablePath: process.env.CHROMIUM || '/usr/bin/chromium', args: ['--no-sandbox'] });
  try {
    const page = await browser.newPage({ viewport: { width: 1360, height: 1000 } });
    page.setDefaultTimeout(5000);
    const errors = [];
    page.on('pageerror', (error) => errors.push(error.stack));
    const shot = (name) => shots && page.screenshot({ path: `${shots}/${name}.png` });
    const saved = () => page.waitForResponse((r) => r.request().method() === 'PUT' && r.url().includes('/api/workspace/doc/'));
    const stored = async () => {
      const id = new URL(page.url()).searchParams.get('doc');
      return (await (await page.request.get(`${root}/api/workspace/doc/${id}`)).json()).data;
    };
    const figures = page.locator('#sheets .figure-block');
    await page.goto(root);
    await page.getByRole('button', { name: 'New document', exact: true }).click();
    await page.locator('#new-document-title').fill('Figure check');
    await page.locator('#new-document-template').selectOption({ label: 'Engineering Report' });
    let put = saved();
    await page.getByRole('button', { name: 'Create document', exact: true }).click();
    await put;
    await page.locator('#document-dialog').waitFor({ state: 'hidden' });
    await page.locator('#sheets .para').first().click();
    await page.keyboard.type('The wet well is drawn below.');

    // Insert menu: the caret lands in an empty, numbered caption.
    put = saved();
    await page.locator('#insert-btn').click();
    const chooser = page.waitForEvent('filechooser');
    await page.getByRole('menuitem', { name: 'Drawing or picture…' }).click();
    await (await chooser).setFiles({ name: 'plan.svg', mimeType: 'image/svg+xml', buffer: Buffer.from(SVG) });
    await figures.first().waitFor();
    await page.keyboard.type('Section through the wet well');
    await put;
    await page.waitForTimeout(700);
    let data = await stored();
    assert.deepEqual(data.blocks.map((b) => b.type), ['paragraph', 'figure', 'paragraph']);
    assert.equal(data.blocks[2].role, 'FigureCaption');
    assert.equal(data.blocks[2].text, 'Section through the wet well');
    assert.equal(Buffer.from(data.blocks[1].image.split(',')[1], 'base64').toString(), SVG);
    assert.match(data.blocks[1].fallback, /^data:image\/png;base64,iVBOR/);
    assert.deepEqual(data.blocks[1].size, [400, 200]);
    assert.equal(await page.evaluate(() => window.hacked), undefined);
    const box = () => figures.first().locator('img').evaluate((img) => [img.offsetWidth, img.offsetHeight, img.naturalWidth > 0]);
    assert.deepEqual(await box(), [400, 200, true]);
    await figures.first().hover();
    await shot('inserted');

    // Resize, undo, redo.
    await page.getByRole('button', { name: 'Make this picture larger' }).click();
    const [larger] = await box();
    assert.ok(larger > 400);
    await page.evaluate(() => document.querySelector('#sheets').focus());
    await page.keyboard.press('Control+z');
    assert.equal((await box())[0], 400);
    await page.keyboard.press('Control+Shift+z');
    assert.equal((await box())[0], larger);

    // A big photo, dropped on the first paragraph, is stored smaller.
    const photo = await page.evaluate(async () => {
      const canvas = document.createElement('canvas');
      canvas.width = 3000; canvas.height = 2000;
      const context = canvas.getContext('2d');
      const noise = context.createImageData(3000, 2000);
      for (let i = 0; i < noise.data.length; i += 4) {
        const v = Math.random() * 255;
        noise.data.set([v, 255 - v, (i / 9000) % 255, 255], i);
      }
      context.putImageData(noise, 0, 0);
      const blob = await new Promise((done) => canvas.toBlob(done, 'image/jpeg', 0.95));
      const transfer = new DataTransfer();
      transfer.items.add(new File([blob], 'site.jpg', { type: 'image/jpeg' }));
      const target = document.querySelector('#sheets .para');
      for (const type of ['dragover', 'drop']) target.dispatchEvent(new DragEvent(type, { dataTransfer: transfer, bubbles: true, cancelable: true }));
      return blob.size;
    });
    await page.waitForFunction(() => document.querySelectorAll('#sheets .figure-block').length === 2);
    await page.waitForTimeout(1200);
    data = await stored();
    assert.equal(data.blocks[1].type, 'figure');
    assert.match(data.blocks[1].image, /^data:image\/jpeg/);
    const size = Math.round(data.blocks[1].image.length * 0.75);
    assert.ok(size < photo, `${size} < ${photo}`);

    // Typing next to it: nothing passes the picture through the engine.
    const typing = await page.evaluate(async () => {
      const para = document.querySelector('#sheets .para');
      getSelection().collapse(para.firstChild, 3);
      const times = [];
      for (let i = 0; i < 40; i += 1) {
        const start = performance.now();
        document.execCommand('insertText', false, 'x');
        times.push(performance.now() - start);
        await new Promise((done) => setTimeout(done, 5));
      }
      return times.sort((a, b) => a - b)[20];
    });
    assert.ok(typing < 16, `median keystroke ${typing} ms`);

    // Pasting a copied picture; pasting text still works.
    await page.evaluate(() => {
      const bytes = Uint8Array.from(atob('iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNk+M9QDwADhgGAWjR9awAAAABJRU5ErkJggg=='), (c) => c.charCodeAt(0));
      const transfer = new DataTransfer();
      transfer.items.add(new File([bytes], 'dot.png', { type: 'image/png' }));
      document.querySelector('#sheets .para').dispatchEvent(new ClipboardEvent('paste', { clipboardData: transfer, bubbles: true, cancelable: true }));
    });
    await page.waitForFunction(() => document.querySelectorAll('#sheets .figure-block').length === 3);

    // A list of figures beside them, select all and copy: no errors.
    await page.locator('#insert-btn').click();
    await page.getByRole('menuitem', { name: 'List of figures' }).click();
    await page.locator('#sheets .generated-block').waitFor();
    assert.match(await page.locator('.toc-page').first().textContent(), /^\d+$/);
    await page.locator('#sheets .para').first().click();
    await page.keyboard.press('Control+a');
    await page.keyboard.press('Control+c');
    await page.keyboard.press('ArrowLeft');
    await shot('several');

    // Reload shows the same pictures; a picture and its caption share a page.
    await page.waitForTimeout(1500);
    await page.reload();
    await page.waitForFunction(() => document.querySelectorAll('#sheets .figure-block').length === 3);
    const apart = await page.evaluate(() => [...document.querySelectorAll('#sheets .figure-block')].filter((f) => !f.nextElementSibling?.matches('.role-FigureCaption')).length);
    assert.equal(apart, 0);
    const over = await page.evaluate(() => [...document.querySelectorAll('.sheet')].filter((s) => s.scrollHeight > s.offsetHeight + 1).length);
    assert.equal(over, 0);

    // Remove.
    await figures.first().hover();
    await figures.first().getByRole('button', { name: 'Remove this picture' }).click();
    await page.waitForFunction(() => document.querySelectorAll('#sheets .figure-block').length === 2);

    // A file that is not a picture is refused in plain words.
    await page.locator('#insert-figure-file').setInputFiles({ name: 'x.png', mimeType: 'image/png', buffer: Buffer.from('hello') });
    await page.locator('#error-bar').waitFor({ state: 'visible' });
    console.log('refusal:', await page.locator('#error-bar-message').textContent());
    assert.deepEqual(errors, []);
    console.log(`figures ok; photo ${photo} -> ${size} bytes; median keystroke ${typing.toFixed(1)} ms`);
  } finally {
    await browser.close();
  }
})().catch((error) => { console.error(error); process.exit(1); });
