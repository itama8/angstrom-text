// NODE_PATH pointing at playwright-core, Chromium, and a disposable Angstrom
// --workspace server are required. Never run against a workspace you care about.
const assert = require('node:assert/strict');
const { chromium } = require('playwright-core');
const root = process.argv[2];
if (!root) throw new Error('Pass the URL of a disposable --workspace server');
const rule = '\nSidebar {\n  font-size: 19pt;\n}\n';
const draft = '\nDraft-only {\n  font-size: 20pt;\n}\n';

(async () => {
  const browser = await chromium.launch({ executablePath: process.env.CHROMIUM || '/usr/bin/chromium', args: ['--no-sandbox'] });
  try {
    const laptop = await browser.newPage({ viewport: { width: 1360, height: 900 } });
    const phone = await browser.newPage({ viewport: { width: 390, height: 844 }, isMobile: true, hasTouch: true });
    const errors = [];
    for (const page of [laptop, phone]) page.on('pageerror', (error) => errors.push(error.stack));
    const tap = (page, name) => page.getByRole('button', { name, exact: true }).click();
    const menu = () => laptop.locator('#template-btn').click();
    const choose = (name) => laptop.getByRole('menuitemradio', { name, exact: true }).click();
    const rules = laptop.locator('#rules-input');
    const put = (page, path) => page.waitForResponse((response) => response.request().method() === 'PUT' && response.url().includes(path));
    await laptop.goto(root);
    await tap(laptop, 'New document');
    await laptop.locator('#new-document-title').fill('Intake design');
    let saved = put(laptop, '/api/workspace/doc/');
    await tap(laptop, 'Create document');
    assert.equal((await saved).status(), 200);
    await laptop.locator('#document-dialog').waitFor({ state: 'hidden' });
    const url = laptop.url();
    const id = new URL(url).searchParams.get('doc');
    assert.ok(id);
    const docApi = `/api/workspace/doc/${id}`;
    await laptop.getByRole('button', { name: 'Open on a phone', exact: true }).click();
    assert.match(await laptop.locator('#share-url').textContent(), new RegExp(`\\?doc=${id}$`));
    await laptop.keyboard.press('Escape');

    await tap(laptop, 'Typesetting');
    const original = await rules.inputValue();
    await rules.fill(original + draft);
    await tap(laptop, 'Close');
    await laptop.reload();
    await tap(laptop, 'Typesetting');
    assert.match(await rules.inputValue(), /Draft-only/);
    await rules.fill(original + rule);
    const catalogSaved = put(laptop, '/api/workspace/templates');
    saved = put(laptop, docApi);
    await tap(laptop, 'Apply');
    assert.equal((await catalogSaved).status(), 200);
    assert.equal((await saved).status(), 200);

    await menu();
    saved = put(laptop, docApi);
    await choose('Essay');
    assert.equal((await saved).status(), 200);
    assert.equal(await laptop.locator('#template-dialog').evaluate((dialog) => dialog.open), false);
    assert.equal(await laptop.locator('#template-active').textContent(), 'Essay');
    saved = put(laptop, docApi);
    await choose('Default');
    assert.equal((await saved).status(), 200);
    assert.equal(await laptop.locator('#template-active').textContent(), 'Default');
    assert.match((await (await laptop.request.get(new URL(docApi, root).href)).json()).data.template, /Sidebar/);
    await laptop.keyboard.press('Escape');

    await phone.goto(url);
    await phone.locator('#sheets .para').first().waitFor();
    await phone.getByRole('button', { name: 'More tools' }).click();
    await phone.getByRole('button', { name: 'Open document', exact: true }).waitFor();
    await phone.getByRole('button', { name: 'Collapse tools' }).click();
    await laptop.locator('#sheets .para').first().click();
    saved = put(laptop, docApi);
    await laptop.keyboard.insertText('Pump flow on laptop');
    assert.equal((await saved).status(), 200);
    await phone.getByText('Pump flow on laptop', { exact: true }).waitFor({ timeout: 8000 });

    // Hold the phone's reads to deterministically exercise a stale write.
    await phone.route(`**${docApi}`, (route) => route.request().method() === 'GET' ? route.abort() : route.continue());
    saved = put(laptop, docApi);
    await laptop.keyboard.press('End');
    await laptop.keyboard.insertText(' — latest');
    assert.equal((await saved).status(), 200);
    saved = put(phone, docApi);
    await phone.locator('#sheets .para').first().click();
    await phone.keyboard.press('End');
    await phone.keyboard.insertText(' — my phone draft');
    assert.equal((await saved).status(), 409);
    await phone.getByText(/Two drafts — not overwritten/).last().waitFor();
    await tap(phone, 'Save a copy');
    await phone.waitForURL((next) => next.searchParams.get('doc') !== id);
    await phone.getByText(/my phone draft/).waitFor();
    assert.match((await (await laptop.request.get(new URL(docApi, root).href)).json()).data.blocks[0].text, /latest/);

    await menu();
    await laptop.getByRole('menuitem', { name: 'Compare Default with original' }).click();
    assert.match(await laptop.locator('#template-dialog-content').textContent(), /Sidebar/);
    const restored = put(laptop, '/api/workspace/templates');
    await tap(laptop, 'Restore original');
    assert.equal((await restored).status(), 200);
    assert.match((await (await laptop.request.get(new URL(docApi, root).href)).json()).data.template, /Sidebar/, 'reset must not modify the report');

    await menu();
    await laptop.getByRole('menuitem', { name: 'Edit Notes', exact: true }).click();
    await rules.fill((await rules.inputValue()) + rule);
    const libraryOnly = put(laptop, '/api/workspace/templates');
    await tap(laptop, 'Save template');
    assert.equal((await libraryOnly).status(), 200);
    const templates = await (await laptop.request.get(new URL('/api/workspace/templates', root).href)).json();
    assert.match(templates.data.overrides.notes, /Sidebar/);
    const afterLibrary = await (await laptop.request.get(new URL(docApi, root).href)).json();
    assert.equal(afterLibrary.data.templateId, 'default');
    assert.match(afterLibrary.data.blocks[0].text, /latest/);

    const copyId = new URL(phone.url()).searchParams.get('doc');
    const copyApi = `/api/workspace/doc/${copyId}`;
    await phone.locator('#save-attention').waitFor({ state: 'hidden' });
    const blockWrites = (route) => route.request().method() === 'PUT' ? route.abort() : route.continue();
    await phone.route(`**${copyApi}`, blockWrites);
    await phone.locator('#sheets .para').first().click();
    await phone.keyboard.press('End');
    await phone.keyboard.insertText(' — offline edit');
    await phone.getByText(/Couldn’t reach the computer/).waitFor();
    await phone.unroute(`**${copyApi}`, blockWrites);
    saved = put(phone, copyApi);
    await tap(phone, 'Retry');
    assert.equal((await saved).status(), 200);
    assert.match((await (await laptop.request.get(new URL(copyApi, root).href)).json()).data.blocks[0].text, /offline edit/);
    assert.deepEqual(errors, []);
    console.log('Storage browser smoke passed (desktop and phone-sized Chromium contexts).');
  } finally { await browser.close(); }
})().catch((error) => { console.error(error); process.exitCode = 1; });
