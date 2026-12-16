import init, * as wasm from "./pkg/angstrom_wasm.js";

const $ = (selector) => document.querySelector(selector);
const encoder = new TextEncoder();

let doc = null;
let templateInfo = null;
let markers = new Map();
let flowState = null;
let activeParaId = null;
let activeBlockId = null;
let undoStack = [];
let redoStack = [];
let lastOpMs = 0;
let saveTimer = null;
let focusSnapshot = null;
let historyPushed = false;
let pendingFocus = null;
let rulesOpen = false;
let previewTemplate = null;
let previewedStyle = null;
let stylePreviewTimer = null;
let pendingSelection = null;
let showErrorTimer = null;

function callWasm(fn) {
  const start = performance.now();
  try {
    return fn();
  } finally {
    lastOpMs = performance.now() - start;
  }
}

function showError(message) {
  const bar = $("#error-bar");
  bar.textContent = String(message);
  bar.hidden = false;
  clearTimeout(showErrorTimer);
  showErrorTimer = setTimeout(() => {
    bar.hidden = true;
  }, 5000);
}

function validateDocJson(text) {
  JSON.parse(text);
  callWasm(() => wasm.validate_document(text));
}

function findTopParagraph(id) {
  return doc.blocks.find((block) => block.type === "paragraph" && block.id === id) ?? null;
}

function findBlock(id) {
  return doc.blocks.find((block) => block.id === id) ?? null;
}

function findCell(tableId, row, column) {
  const block = findBlock(tableId);
  if (!block || block.type !== "table") return null;
  return block.rows?.[row]?.[column] ?? null;
}

function collectIds() {
  const ids = new Set();
  for (const block of doc.blocks) {
    ids.add(block.id);
    if (block.type === "table") {
      for (const row of block.rows) {
        for (const cell of row) {
          if (cell) for (const paragraph of cell.paragraphs) ids.add(paragraph.id);
        }
      }
    }
  }
  return ids;
}

function nextId(prefix) {
  const ids = collectIds();
  let index = ids.size + 1;
  let candidate;
  do {
    candidate = `${prefix}${index++}`;
  } while (ids.has(candidate));
  return candidate;
}

function normalizeInlineText(text) {
  return text.replace(/\r/g, "").replace(/\n+/g, " ");
}

function cssEscape(id) {
  return window.CSS?.escape ? CSS.escape(id) : String(id).replace(/"/g, '\\"');
}

function escapeHtml(text) {
  return String(text)
    .replace(/&/g, "&amp;")
    .replace(/</g, "&lt;")
    .replace(/>/g, "&gt;")
    .replace(/"/g, "&quot;");
}

function styleMoves(oldInfo, newInfo) {
  const oldNames = oldInfo.styles.map((style) => style.name);
  const newNames = newInfo.styles.map((style) => style.name);
  const gone = oldNames.filter((name) => !newNames.includes(name));
  const added = newNames.filter((name) => !oldNames.includes(name));
  const renamed =
    gone.length === 1 &&
    added.length === 1 &&
    oldNames.indexOf(gone[0]) === newNames.indexOf(added[0]);
  const fallback = newNames.includes("Body") ? "Body" : newNames[0];
  const moves = new Map();
  for (const name of gone) moves.set(name, renamed ? added[0] : fallback);
  return moves;
}

function activeTemplateSource() {
  return previewTemplate ? previewTemplate.source : doc.template;
}

function activeTemplateInfo() {
  return previewTemplate ? previewTemplate.info : templateInfo;
}

function styleRuleCss(className, style) {
  const indent = style.resolved["text-indent"];
  const hang = indent ? `calc(-1 * ${indent})` : "0px";
  let css = `.${className} {`;
  for (const [key, value] of Object.entries(style.resolved)) {
    if (key === "next" || key === "marker") continue;
    css += `${key}: ${value};`;
  }
  css += `--hang: ${hang};}\n`;
  return css;
}

function generateTemplateCss(info, aliases = null) {
  let css = "";
  const names = new Set(info.styles.map((style) => style.name));
  for (const style of info.styles) {
    css += styleRuleCss(`role-${style.name}`, style);
  }
  if (aliases) {
    for (const [oldName, targetName] of aliases) {
      if (names.has(oldName)) continue;
      const target = info.styles.find((style) => style.name === targetName);
      if (target) css += styleRuleCss(`role-${oldName}`, target);
    }
  }
  return css;
}

function applyTemplateVars(source) {
  const baseSheet = JSON.parse(callWasm(() => wasm.sheet_metrics(source, 0, null)));
  const root = document.documentElement.style;
  root.setProperty("--paper-width", `${baseSheet.width}px`);
  root.setProperty("--measure", `${baseSheet.measure}px`);
  root.setProperty("--margin", `${baseSheet.margin}px`);
  root.setProperty("--gap", `${baseSheet.gap}px`);
}

function refreshTemplate() {
  templateInfo = JSON.parse(callWasm(() => wasm.parse_template(doc.template)));
  applyTemplateVars(doc.template);
  $("#template-css").textContent = generateTemplateCss(templateInfo);
  renderStyleButtons();
}

function applyPreviewCss(source, info) {
  const aliases = styleMoves(templateInfo, info);
  $("#template-css").textContent = generateTemplateCss(info, aliases);
  applyTemplateVars(source);
}

function derivedDocJson() {
  if (!previewTemplate) return JSON.stringify(doc);
  const clone = JSON.parse(JSON.stringify(doc));
  clone.template = previewTemplate.source;
  const info = previewTemplate.info;
  const names = new Set(info.styles.map((style) => style.name));
  const moves = styleMoves(templateInfo, info);
  const fallback = names.has("Body") ? "Body" : info.styles[0]?.name ?? "Body";
  const mapRole = (role) =>
    names.has(role) ? role : (moves.get(role) ?? fallback);
  for (const block of clone.blocks) {
    if (block.type === "paragraph") block.role = mapRole(block.role);
    else {
      for (const row of block.rows) {
        for (const cell of row) {
          if (!cell) continue;
          for (const paragraph of cell.paragraphs) {
            paragraph.role = mapRole(paragraph.role);
          }
        }
      }
    }
  }
  return JSON.stringify(clone);
}

function activeParaRole() {
  const paragraph = activeParaId ? findTopParagraph(activeParaId) : null;
  return paragraph?.role ?? null;
}

function updateActiveStyle() {
  const role = activeParaRole();
  for (const button of document.querySelectorAll("#styles button")) {
    button.setAttribute("aria-pressed", String(button.dataset.role === role));
  }
}

function renderStyleButtons() {
  const container = $("#styles");
  container.innerHTML = "";
  templateInfo.styles.forEach((style, index) => {
    const button = document.createElement("button");
    const label = document.createElement("span");
    label.textContent = style.name;
    button.appendChild(label);
    if (index < 9) {
      const key = document.createElement("kbd");
      key.textContent = `Alt ${index + 1}`;
      button.appendChild(key);
      button.setAttribute("aria-keyshortcuts", `Alt+${index + 1}`);
    }
    button.dataset.role = style.name;
    button.setAttribute("aria-pressed", String(activeParaRole() === style.name));
    button.addEventListener("mousedown", (event) => event.preventDefault());
    button.addEventListener("pointerenter", (event) => {
      if (event.pointerType === "mouse") scheduleStylePreview(style.name);
    });
    button.addEventListener("pointerleave", clearStylePreview);
    button.addEventListener("focus", () => scheduleStylePreview(style.name));
    button.addEventListener("blur", clearStylePreview);
    button.addEventListener("click", () => {
      clearStylePreview();
      applyStyle(style.name);
    });
    container.appendChild(button);
  });
}

function refreshMarkers() {
  try {
    const entries = JSON.parse(callWasm(() => wasm.numbers(derivedDocJson())));
    markers = new Map(entries.map((entry) => [entry.id, entry.marker]));
  } catch (err) {
    showError(String(err));
  }
}

function applyResult(json, { history = true } = {}) {
  if (history) {
    undoStack.push(JSON.stringify(doc));
    if (undoStack.length > 100) undoStack.shift();
    redoStack = [];
  }
  doc = JSON.parse(json);
  afterChange();
}

function afterChange() {
  refreshTemplate();
  render();
  scheduleSave();
  if (!rulesOpen) $("#rules-input").value = doc.template;
}

function scheduleSave() {
  clearTimeout(saveTimer);
  saveTimer = setTimeout(saveNow, 350);
}

let saveStatusTimer = null;
function setSaveStatus(message, failed = false) {
  const element = $("#save-status");
  if (!element) return;
  element.textContent = message;
  element.classList.toggle("failure", failed);
  clearTimeout(saveStatusTimer);
  if (!failed) {
    saveStatusTimer = setTimeout(() => {
      element.textContent = "";
    }, 1600);
  }
}

async function saveNow() {
  const json = JSON.stringify(doc);
  let storedLocally = false;
  try {
    localStorage.setItem("angstrom.doc.v1", json);
    storedLocally = true;
  } catch {}
  let storedOnServer = false;
  try {
    const response = await fetch("/api/doc", {
      method: "PUT",
      headers: { "Content-Type": "application/json" },
      body: json,
    });
    storedOnServer = response.ok;
  } catch {}
  if (storedOnServer) setSaveStatus("Saved");
  else if (storedLocally) setSaveStatus("Saved locally");
  else setSaveStatus("Save failed", true);
}

async function fetchTemplate(name) {
  const response = await fetch(`/templates/${name}.template`);
  if (!response.ok) throw new Error(`cannot load ${name} template`);
  return await response.text();
}

async function loadInitialDoc() {
  try {
    const response = await fetch("/api/doc");
    if (response.status === 200) {
      const text = await response.text();
      validateDocJson(text);
      return text;
    }
  } catch {}
  try {
    const saved = localStorage.getItem("angstrom.doc.v1");
    if (saved) {
      validateDocJson(saved);
      return saved;
    }
  } catch {}
  return await sampleDocument();
}

async function sampleDocument() {
  let template;
  try {
    template = await fetchTemplate("proposal");
  } catch {
    template = wasm.default_template();
  }
  let idCounter = 17;
  const cell = (text) => ({
    rowSpan: 1,
    colSpan: 1,
    paragraphs: [{ type: "paragraph", id: `p${idCounter++}`, role: "Body", text }],
  });
  const paragraph = (id, role, text) => ({ type: "paragraph", id, role, text });
  const documentObject = {
    version: 2,
    template,
    blocks: [
      paragraph("p1", "Title", "Rainwater Harvesting Retrofit"),
      paragraph("p2", "Subtitle", "Alder Street School — Feasibility & Outline Design"),
      paragraph("p3", "Meta", "Prepared for the Alder Street School Board · December 2026"),
      paragraph("p4", "Heading", "Context and objectives"),
      paragraph(
        "p5",
        "Body",
        "Alder Street School draws most of its non-potable water from the municipal network. A modest roof-capture retrofit can cut irrigation demand and give science classes a live demonstration of water reuse.",
      ),
      paragraph("p6", "Point", "Reduce potable water demand by at least 35% during the irrigation season."),
      paragraph("p7", "Point", "Provide a measurable teaching resource for the science curriculum."),
      paragraph("p8", "Heading2", "Design basis"),
      paragraph(
        "p9",
        "Body",
        "The scheme captures roof runoff from the gymnasium and west wing and stores it in two underground tanks beside the sports court.",
      ),
      paragraph(
        "p10",
        "Finding",
        "Peak monthly demand exceeds harvested supply in July and August, so a small top-up connection remains necessary.",
      ),
      { ...paragraph("p11", "TableCaption", "Projected demand and harvested supply by stage"), page: "Landscape" },
      {
        type: "table",
        id: "t1",
        page: "Landscape",
        freeze: { rows: 1, columns: 0 },
        rows: [
          [cell("Stage"), cell("Roof area (m²)"), cell("Demand (kL/yr)"), cell("Harvest (kL/yr)"), cell("Coverage (%)")],
          [cell("Gymnasium"), cell("1,240"), cell("310"), cell("285"), cell("92")],
          [cell("West wing"), cell("860"), cell("190"), cell("160"), cell("84")],
          [cell("Combined"), cell("2,100"), cell("500"), cell("445"), cell("89")],
        ],
      },
      paragraph(
        "p12",
        "Note",
        "Assumptions: 620 mm mean annual rainfall, runoff coefficient 0.85, and current irrigation demand.",
      ),
      paragraph("p13", "Heading", "Recommendations"),
      paragraph(
        "p14",
        "Body",
        "Proceed to detailed design with a phased construction schedule that keeps the sports court open through term time.",
      ),
      paragraph("p15", "Quote", "“A small, well-instrumented system teaches more than a large one nobody can see.”"),
      paragraph(
        "p16",
        "Callout",
        "Next step: confirm roof condition and tank siting with the facilities team before March.",
      ),
    ],
    marks: [],
  };
  const json = JSON.stringify(documentObject);
  try {
    validateDocJson(json);
    return json;
  } catch (err) {
    const fallbackTemplate = wasm.default_template();
    return JSON.stringify({
      version: 2,
      template: fallbackTemplate,
      blocks: [
        { type: "paragraph", id: "p1", role: "Title", text: "Untitled report" },
        { type: "paragraph", id: "p2", role: "Body", text: "Start writing…" },
      ],
      marks: [],
    });
  }
}

// ---------------------------------------------------------------------------
// Pagination & rendering
// ---------------------------------------------------------------------------

const EMPHASIS_TAGS = { bold: "strong", italic: "em", underline: "u" };

function localMarksForParagraph(paragraphId, text, flowParagraphs) {
  const order = new Map(flowParagraphs.map((paragraph, index) => [paragraph.id, index]));
  const index = order.get(paragraphId);
  if (index === undefined) return [];
  const result = [];
  for (const mark of doc.marks) {
    const fromIndex = order.get(mark.from.id);
    const toIndex = order.get(mark.to.id);
    if (fromIndex === undefined || toIndex === undefined) continue;
    if (index < fromIndex || index > toIndex) continue;
    const from = mark.from.id === paragraphId ? mark.from.offset : 0;
    const to = mark.to.id === paragraphId ? mark.to.offset : text.length;
    const start = Math.max(0, Math.min(text.length, from));
    const end = Math.max(0, Math.min(text.length, to));
    if (end > start) result.push({ kind: mark.kind, from: start, to: end });
  }
  return result;
}

function renderMarkedText(container, text, marks) {
  const cuts = new Set([0, text.length]);
  for (const mark of marks) {
    cuts.add(Math.max(0, Math.min(text.length, mark.from)));
    cuts.add(Math.max(0, Math.min(text.length, mark.to)));
  }
  const points = [...cuts].sort((a, b) => a - b);
  for (let index = 1; index < points.length; index += 1) {
    const start = points[index - 1];
    const end = points[index];
    if (end <= start) continue;
    let parent = container;
    for (const mark of marks) {
      if (mark.from <= start && mark.to >= end) {
        parent = parent.appendChild(
          document.createElement(EMPHASIS_TAGS[mark.kind] ?? "span"),
        );
      }
    }
    parent.appendChild(document.createTextNode(text.slice(start, end)));
  }
}

function buildParagraphElement(block, editable) {
  const element = document.createElement("div");
  element.className = `para role-${block.role}`;
  element.dataset.id = block.id;
  element.dataset.block = block.id;
  element.dataset.role = block.role;
  const marker = markers.get(block.id);
  if (marker) element.dataset.marker = marker;
  const flow = doc.blocks.filter((entry) => entry.type === "paragraph");
  renderMarkedText(
    element,
    block.text,
    localMarksForParagraph(block.id, block.text, flow),
  );
  if (!editable) return element;

  element.contentEditable = "true";
  element.spellcheck = false;
  element.addEventListener("focus", () => {
    activeParaId = block.id;
    activeBlockId = block.id;
    focusSnapshot = JSON.stringify(doc);
    historyPushed = false;
    updateActiveStyle();
  });
  element.addEventListener("input", () => {
    const paragraph = findTopParagraph(block.id);
    if (paragraph) paragraph.text = normalizeInlineText(element.innerText);
    if (!historyPushed && focusSnapshot) {
      undoStack.push(focusSnapshot);
      if (undoStack.length > 100) undoStack.shift();
      redoStack = [];
      historyPushed = true;
    }
    scheduleSave();
    updateTelemetry();
  });
  element.addEventListener("blur", () => commitParagraphText(block.id, element));
  element.addEventListener("keydown", (event) => handleParagraphKey(event, block.id, element));
  return element;
}

function commitParagraphText(id, element) {
  const paragraph = findTopParagraph(id);
  if (!paragraph) return;
  const text = normalizeInlineText(element.innerText);
  try {
    const json = callWasm(() => wasm.set_paragraph_text(JSON.stringify(doc), id, text));
    doc = JSON.parse(json);
    refreshMarkers();
    const marker = markers.get(id);
    for (const node of document.querySelectorAll(`.para[data-id="${cssEscape(id)}"]`)) {
      if (marker) node.dataset.marker = marker;
      else delete node.dataset.marker;
    }
    scheduleSave();
    updateTelemetry();
  } catch (err) {
    showError(String(err));
  }
}

function caretOffsetIn(element) {
  const selection = window.getSelection();
  if (!selection || !selection.rangeCount) return element.innerText.length;
  const range = selection.getRangeAt(0).cloneRange();
  const prefix = document.createRange();
  prefix.selectNodeContents(element);
  prefix.setEnd(range.startContainer, range.startOffset);
  return prefix.toString().length;
}

function handleParagraphKey(event, id, element) {
  if (event.key === "Enter") {
    event.preventDefault();
    const paragraph = findTopParagraph(id);
    if (!paragraph) return;
    const text = normalizeInlineText(element.innerText);
    const offset = Math.min(caretOffsetIn(element), text.length);
    const before = text.slice(0, offset);
    const after = text.slice(offset);
    const style = templateInfo.styles.find((entry) => entry.name === paragraph.role);
    const nextRole = style?.next ?? paragraph.role;
    const newId = nextId("p");
    const previous = JSON.stringify(doc);
    paragraph.text = before;
    const blockIndex = doc.blocks.findIndex((block) => block.id === id);
    doc.blocks.splice(blockIndex + 1, 0, {
      type: "paragraph",
      id: newId,
      role: nextRole,
      text: after,
    });
    doc.marks = doc.marks.filter((mark) => mark.from.id !== id && mark.to.id !== id);
    try {
      callWasm(() => wasm.validate_document(JSON.stringify(doc)));
    } catch (err) {
      doc = JSON.parse(previous);
      showError(String(err));
      return;
    }
    undoStack.push(previous);
    if (undoStack.length > 100) undoStack.shift();
    redoStack = [];
    pendingFocus = { id: newId, atEnd: false };
    afterChange();
  } else if (
    event.key === "Backspace" &&
    normalizeInlineText(element.innerText) === "" &&
    doc.blocks.length > 1
  ) {
    event.preventDefault();
    const previous = JSON.stringify(doc);
    const blockIndex = doc.blocks.findIndex((block) => block.id === id);
    const previousBlock = doc.blocks[blockIndex - 1] ?? doc.blocks[blockIndex + 1];
    doc.blocks.splice(blockIndex, 1);
    doc.marks = doc.marks.filter((mark) => mark.from.id !== id && mark.to.id !== id);
    try {
      callWasm(() => wasm.validate_document(JSON.stringify(doc)));
    } catch (err) {
      doc = JSON.parse(previous);
      showError(String(err));
      return;
    }
    undoStack.push(previous);
    redoStack = [];
    if (previousBlock?.type === "paragraph") {
      pendingFocus = { id: previousBlock.id, atEnd: true };
    }
    afterChange();
  }
}

function buildTableElement(block, editable) {
  const wrapper = document.createElement("div");
  const table = document.createElement("table");
  table.className = "report-table";
  table.dataset.id = block.id;
  const headerRows = block.freeze?.rows ?? 1;
  block.rows.forEach((row, rowIndex) => {
    const tr = document.createElement("tr");
    if (rowIndex < headerRows) tr.className = "header-row";
    row.forEach((cell, columnIndex) => {
      if (!cell) return;
      const td = document.createElement("td");
      if (cell.rowSpan > 1) td.rowSpan = cell.rowSpan;
      if (cell.colSpan > 1) td.colSpan = cell.colSpan;
      const text = cell.paragraphs.map((paragraph) => paragraph.text).join("\n");
      const role = cell.paragraphs[0]?.role ?? "Body";
      const editableDiv = document.createElement("div");
      editableDiv.className = `cell-edit role-${role}`;
      cell.paragraphs.forEach((paragraph, index) => {
        if (index > 0) editableDiv.appendChild(document.createTextNode("\n"));
        renderMarkedText(
          editableDiv,
          paragraph.text,
          localMarksForParagraph(paragraph.id, paragraph.text, cell.paragraphs),
        );
      });
      if (text.trim() !== "" && /^[\s\-+−]?[\d.,%\s]+$/.test(text.trim())) {
        td.classList.add("numeric");
      }
      if (editable) {
        editableDiv.contentEditable = "true";
        editableDiv.spellcheck = false;
        editableDiv.addEventListener("focus", () => {
          activeBlockId = block.id;
          activeParaId = null;
          updateActiveStyle();
        });
        editableDiv.addEventListener("input", () => {
          const cellObject = findCell(block.id, rowIndex, columnIndex);
          if (cellObject) {
            const lines = editableDiv.innerText.replace(/\r/g, "").split("\n");
            cellObject.paragraphs.forEach((paragraph, index) => {
              if (index < lines.length) paragraph.text = lines[index];
            });
          }
          scheduleSave();
          updateTelemetry();
        });
        editableDiv.addEventListener("blur", () =>
          commitCell(block.id, rowIndex, columnIndex, editableDiv),
        );
      }
      td.appendChild(editableDiv);
      tr.appendChild(td);
    });
    table.appendChild(tr);
  });
  wrapper.appendChild(table);
  return wrapper;
}

function commitCell(tableId, row, column, element) {
  try {
    const text = element.innerText.replace(/\r/g, "");
    const json = callWasm(() => wasm.set_cell(JSON.stringify(doc), tableId, row, column, text));
    doc = JSON.parse(json);
    scheduleSave();
    updateTelemetry();
  } catch (err) {
    showError(String(err));
  }
}

function buildBlockElement(block, { editable }) {
  if (block.type === "paragraph") return buildParagraphElement(block, editable);
  return buildTableElement(block, editable);
}

function measureBlock(block, bench) {
  const sheet = JSON.parse(
    callWasm(() => wasm.sheet_metrics(activeTemplateSource(), 0, block.page ?? null)),
  );
  const width = sheet.measure;
  const element = buildBlockElement(block, { editable: false });
  element.style.width = `${width}px`;
  bench.appendChild(element);
  const rect = element.getBoundingClientRect();
  let measure;
  if (block.type === "paragraph") {
    const computed = getComputedStyle(element);
    const paddingTop = parseFloat(computed.paddingTop) || 0;
    const paddingBottom = parseFloat(computed.paddingBottom) || 0;
    const fontSize = parseFloat(computed.fontSize) || 16;
    let lineHeight = parseFloat(computed.lineHeight);
    if (!Number.isFinite(lineHeight)) lineHeight = fontSize * 1.2;
    const contentHeight = Math.max(0, rect.height - paddingTop - paddingBottom);
    const lines = Math.max(1, Math.round(contentHeight / lineHeight));
    measure = {
      before: paddingTop,
      space: paddingTop,
      after: paddingBottom,
      tail: 0,
      ends: Array.from({ length: lines + 1 }, (_, k) => k * lineHeight),
      starts: Array.from({ length: lines + 1 }, (_, k) => k),
      least: 1000,
      rest: 1000,
      breaks: null,
    };
  } else {
    const rowHeights = Array.from(element.querySelectorAll("tr")).map(
      (tr) => tr.getBoundingClientRect().height,
    );
    const ends = [0];
    for (const height of rowHeights) ends.push(ends[ends.length - 1] + height);
    measure = {
      before: 0,
      space: 0,
      after: 10,
      tail: 0,
      ends,
      starts: ends.map((_, index) => index),
      least: 1000,
      rest: 1000,
      breaks: null,
    };
  }
  bench.removeChild(element);
  const info = activeTemplateInfo();
  const names = new Set(info.styles.map((entry) => entry.name));
  let role = block.role;
  if (!names.has(role) && previewTemplate) {
    const moves = styleMoves(templateInfo, info);
    role = moves.get(role) ?? (names.has("Body") ? "Body" : info.styles[0]?.name);
  }
  const style = info.styles.find((entry) => entry.name === role);
  const keep = block.type === "paragraph" && style && style.next !== style.name;
  return { page: block.page ?? null, keep, measure };
}

function measureBlocks() {
  const bench = document.createElement("div");
  bench.style.cssText =
    "position:fixed;left:-10000px;top:0;visibility:hidden;pointer-events:none;";
  document.body.appendChild(bench);
  const measured = doc.blocks.map((block) => measureBlock(block, bench));
  bench.remove();
  return measured;
}

function render() {
  refreshMarkers();
  const measured = measureBlocks();
  let state;
  try {
    state = JSON.parse(
      callWasm(() =>
        wasm.reflow_pages(
          JSON.stringify({
            template: activeTemplateSource(),
            blocks: measured,
            first: 0,
            end: measured.length,
          }),
        ),
      ),
    );
  } catch (err) {
    showError(String(err));
    state = { pages: [{ block: 0, offset: 0, used: 0, name: null }], pending: null };
  }
  flowState = state;
  renderSheets(state);
  updateTelemetry();
}

function renderSheets(state) {
  const pages = (state.pages ?? []).filter(Boolean);
  if (!pages.length) pages.push({ block: 0, offset: 0, used: 0, name: null });
  const sheetsElement = $("#sheets");
  sheetsElement.innerHTML = "";
  const sheetInfo = new Map();

  for (let index = 0; index < pages.length; index += 1) {
    const page = pages[index];
    const startBlock = page.block;
    let nextStart = index + 1 < pages.length ? pages[index + 1].block : doc.blocks.length;
    if (nextStart <= startBlock) nextStart = startBlock + 1;
    const sheet = JSON.parse(
      callWasm(() =>
        wasm.sheet_metrics(activeTemplateSource(), index, page.name ?? null),
      ),
    );
    sheetInfo.set(sheet.name, sheet);

    const frame = document.createElement("div");
    frame.className = "sheet-frame";
    frame.dataset.width = sheet.width;
    frame.dataset.height = sheet.height;
    const sheetElement = document.createElement("div");
    sheetElement.className = "sheet";
    sheetElement.dataset.sheet = sheet.name;
    sheetElement.style.width = `${sheet.width}px`;
    sheetElement.style.height = `${sheet.height}px`;
    sheetElement.style.padding = `${sheet.margin}px`;
    for (let blockIndex = startBlock; blockIndex < Math.min(nextStart, doc.blocks.length); blockIndex += 1) {
      sheetElement.appendChild(buildBlockElement(doc.blocks[blockIndex], { editable: true }));
    }
    frame.appendChild(sheetElement);
    sheetsElement.appendChild(frame);
  }

  let printCss = "";
  for (const [name, sheet] of sheetInfo) {
    printCss += `@page page_${name} { size: ${sheet.paper[0]}mm ${sheet.paper[1]}mm; margin: 0; }\n`;
    printCss += `.sheet[data-sheet="${name}"] { page: page_${name}; }\n`;
  }
  $("#print-css").textContent = printCss;
  fitScale();
  if (pendingFocus) {
    focusParagraph(pendingFocus.id, pendingFocus.atEnd);
    pendingFocus = null;
  }
  if (pendingSelection) {
    selectParagraphRange(pendingSelection.id, pendingSelection.from, pendingSelection.to);
    pendingSelection = null;
  }
}

function fitScale() {
  const article = document.querySelector("article");
  const sheets = $("#sheets");
  const styles = getComputedStyle(sheets);
  const padding = (parseFloat(styles.paddingLeft) || 0) + (parseFloat(styles.paddingRight) || 0);
  const available = Math.max(220, article.clientWidth - padding);
  for (const frame of document.querySelectorAll(".sheet-frame")) {
    const width = Number(frame.dataset.width);
    const height = Number(frame.dataset.height);
    const scale = Math.min(1, available / width);
    frame.style.width = `${width * scale}px`;
    frame.style.height = `${height * scale}px`;
    const sheet = frame.querySelector(".sheet");
    sheet.style.transform = scale < 1 ? `scale(${scale})` : "";
  }
}

function focusParagraph(id, atEnd) {
  const element = document.querySelector(`.para[data-id="${cssEscape(id)}"]`);
  if (!element) return;
  element.focus();
  const range = document.createRange();
  range.selectNodeContents(element);
  range.collapse(!atEnd);
  const selection = window.getSelection();
  selection.removeAllRanges();
  selection.addRange(range);
}

function selectParagraphRange(id, from, to) {
  const element = document.querySelector(`.para[data-id="${cssEscape(id)}"]`);
  if (!element) return;
  element.focus();
  const walker = document.createTreeWalker(element, NodeFilter.SHOW_TEXT);
  let position = 0;
  let startNode = null;
  let startOffset = 0;
  let endNode = null;
  let endOffset = 0;
  while (walker.nextNode()) {
    const node = walker.currentNode;
    const length = node.nodeValue.length;
    if (!startNode && from <= position + length) {
      startNode = node;
      startOffset = Math.max(0, from - position);
    }
    if (to <= position + length) {
      endNode = node;
      endOffset = Math.max(0, to - position);
      break;
    }
    position += length;
  }
  const range = document.createRange();
  if (!startNode || !endNode) {
    range.selectNodeContents(element);
    range.collapse(false);
  } else {
    range.setStart(startNode, Math.min(startOffset, startNode.nodeValue.length));
    range.setEnd(endNode, Math.min(endOffset, endNode.nodeValue.length));
  }
  const selection = window.getSelection();
  selection.removeAllRanges();
  selection.addRange(range);
}

function updateTelemetry() {
  let words = 0;
  for (const block of doc.blocks) {
    if (block.type === "paragraph") {
      words += block.text.trim() ? block.text.trim().split(/\s+/).length : 0;
    } else {
      for (const row of block.rows) {
        for (const cell of row) {
          if (!cell) continue;
          for (const paragraph of cell.paragraphs) {
            words += paragraph.text.trim() ? paragraph.text.trim().split(/\s+/).length : 0;
          }
        }
      }
    }
  }
  const pages = flowState?.pages?.filter(Boolean).length ?? 1;
  $("#telemetry").textContent = `${lastOpMs.toFixed(2)} ms · ${pages} page${pages === 1 ? "" : "s"} · ${words} words`;
}

// ---------------------------------------------------------------------------
// Operations
// ---------------------------------------------------------------------------

function selectedTopParagraphIds() {
  const selection = window.getSelection();
  if (!selection || !selection.rangeCount || selection.isCollapsed) return [];
  const range = selection.getRangeAt(0);
  const startElement = closestPara(range.startContainer);
  const endElement = closestPara(range.endContainer);
  if (!startElement || !endElement) return [];
  const startIndex = doc.blocks.findIndex((block) => block.id === startElement.dataset.id);
  const endIndex = doc.blocks.findIndex((block) => block.id === endElement.dataset.id);
  if (startIndex < 0 || endIndex < startIndex) return [];
  const ids = [];
  for (let index = startIndex; index <= endIndex; index += 1) {
    if (doc.blocks[index].type === "paragraph") ids.push(doc.blocks[index].id);
  }
  return ids;
}

function clearStylePreview() {
  clearTimeout(stylePreviewTimer);
  if (!previewedStyle) return;
  for (const item of previewedStyle) {
    item.element.className = item.className;
    item.element.dataset.role = item.role;
  }
  previewedStyle = null;
}

function scheduleStylePreview(role) {
  clearTimeout(stylePreviewTimer);
  stylePreviewTimer = setTimeout(() => {
    const selection = window.getSelection();
    if (!selection || selection.isCollapsed) return;
    const range = selection.getRangeAt(0);
    const startElement = closestPara(range.startContainer);
    const endElement = closestPara(range.endContainer);
    if (!startElement || !endElement) return;
    const startIndex = doc.blocks.findIndex((block) => block.id === startElement.dataset.id);
    const endIndex = doc.blocks.findIndex((block) => block.id === endElement.dataset.id);
    if (startIndex < 0 || endIndex < startIndex) return;
    clearStylePreview();
    previewedStyle = [];
    for (let index = startIndex; index <= endIndex; index += 1) {
      const block = doc.blocks[index];
      if (block.type !== "paragraph") continue;
      const element = document.querySelector(`.para[data-id="${cssEscape(block.id)}"]`);
      if (!element) continue;
      previewedStyle.push({
        element,
        className: element.className,
        role: element.dataset.role,
      });
      element.className = `para role-${role}`;
      element.dataset.role = role;
    }
  }, 230);
}

function applyStyle(role) {
  clearStylePreview();
  let ids = selectedTopParagraphIds();
  if (!ids.length) {
    const id = activeParaId ?? doc.blocks.find((block) => block.type === "paragraph")?.id;
    if (!id) return;
    ids = [id];
  }
  try {
    let json = JSON.stringify(doc);
    for (const id of ids) {
      json = callWasm(() => wasm.style_block(json, id, role));
    }
    activeParaId = ids[0];
    applyResult(json);
  } catch (err) {
    showError(String(err));
  }
}

function cyclePage() {
  const selected = selectedTopParagraphIds();
  let firstId;
  let lastId;
  if (selected.length) {
    firstId = selected[0];
    lastId = selected[selected.length - 1];
  } else {
    const id = activeBlockId ?? activeParaId ?? doc.blocks[0]?.id;
    if (!id) return;
    firstId = id;
    lastId = id;
  }
  const block = findBlock(firstId);
  if (!block) return;
  const names = [null, ...templateInfo.page.named.map((entry) => entry.name)];
  const current = block.page ?? null;
  const next = names[(names.indexOf(current) + 1) % names.length];
  try {
    const json = callWasm(() =>
      wasm.set_page(
        JSON.stringify(doc),
        firstId,
        lastId,
        next === null ? undefined : next,
      ),
    );
    applyResult(json);
  } catch (err) {
    showError(String(err));
  }
}

async function swapTemplate(name) {
  if (!name) return;
  let source;
  try {
    source = name === "default" ? wasm.default_template() : await fetchTemplate(name);
  } catch (err) {
    showError(String(err));
    return;
  }
  try {
    const json = callWasm(() => wasm.apply_template(JSON.stringify(doc), source));
    applyResult(json);
  } catch (err) {
    showError(String(err));
  }
}

function closestPara(node) {
  if (!node) return null;
  const element = node.nodeType === 1 ? node : node.parentElement;
  return element?.closest(".para[data-id]") ?? null;
}

function offsetAt(element, container, offset) {
  const range = document.createRange();
  range.selectNodeContents(element);
  range.setEnd(container, offset);
  return range.toString().length;
}

function toggleMark(kind) {
  const selection = window.getSelection();
  if (!selection || !selection.rangeCount || selection.isCollapsed) return;
  const range = selection.getRangeAt(0);
  const startElement = closestPara(range.startContainer);
  const endElement = closestPara(range.endContainer);
  if (!startElement || !endElement) return;
  const startId = startElement.dataset.id;
  const endId = endElement.dataset.id;
  const from = offsetAt(startElement, range.startContainer, range.startOffset);
  const to =
    startElement === endElement
      ? offsetAt(startElement, range.endContainer, range.endOffset)
      : offsetAt(endElement, range.endContainer, range.endOffset);
  if (startElement === endElement && to <= from) return;
  if (startElement !== endElement) {
    const startIndex = doc.blocks.findIndex((block) => block.id === startId);
    const endIndex = doc.blocks.findIndex((block) => block.id === endId);
    if (startIndex < 0 || endIndex <= startIndex) return;
  }
  try {
    const json = callWasm(() =>
      wasm.toggle_mark(JSON.stringify(doc), startId, from, endId, to, kind),
    );
    pendingSelection = { id: startId, from, to: startElement === endElement ? to : from };
    applyResult(json);
  } catch (err) {
    showError(String(err));
  }
}

function undo() {
  if (!undoStack.length) return;
  redoStack.push(JSON.stringify(doc));
  doc = JSON.parse(undoStack.pop());
  afterChange();
}

function redo() {
  if (!redoStack.length) return;
  undoStack.push(JSON.stringify(doc));
  doc = JSON.parse(redoStack.pop());
  afterChange();
}

// ---------------------------------------------------------------------------
// Rules panel
// ---------------------------------------------------------------------------

function utf16ToByte(text, index) {
  return encoder.encode(text.slice(0, index)).length;
}

function byteToUtf16(text, byteIndex) {
  let bytes = 0;
  let index = 0;
  for (const ch of text) {
    const length = encoder.encode(ch).length;
    if (bytes + length > byteIndex) break;
    bytes += length;
    index += ch.length;
    if (bytes === byteIndex) break;
  }
  return index;
}

function ruleOffset(source, role) {
  const escaped = role.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");
  const match = new RegExp(`(?:^|\\})\\s*${escaped}\\s*\\{`).exec(source);
  if (!match) return 0;
  return match.index + match[0].indexOf(role);
}

function updateRulesSuggestion() {
  const box = $("#rules-suggestion");
  if (!rulesOpen) {
    box.hidden = true;
    return;
  }
  const input = $("#rules-input");
  const value = input.value;
  const cursor = utf16ToByte(value, input.selectionStart);
  let result = null;
  try {
    result = JSON.parse(callWasm(() => wasm.assist_complete_at(value, cursor)));
  } catch {}
  if (!result?.replacement) {
    box.hidden = true;
    return;
  }
  const text = result.replacement.text.replace(/\n/g, "⏎ ");
  let html = `<kbd>Tab</kbd> <span class="ghost">${escapeHtml(text)}</span>`;
  if (result.alternatives?.length) {
    const alternatives = result.alternatives
      .map((alternative) => alternative.replace(/\n/g, "⏎ "))
      .join(" | ");
    html += `<span class="alts">  ·  also ${escapeHtml(alternatives)}</span>`;
  }
  box.innerHTML = html;
  box.hidden = false;
}

function rulesPreview() {
  const source = $("#rules-input").value;
  const applyButton = $("#rules-apply");
  const box = $("#rules-diagnostics");
  try {
    const info = JSON.parse(callWasm(() => wasm.parse_template(source)));
    previewTemplate = { source, info };
    applyPreviewCss(source, info);
    render();
    box.innerHTML = '<span class="ok">✓ Template is valid.</span>';
    applyButton.disabled = false;
    updateRulesSuggestion();
    return true;
  } catch (err) {
    let diagnostics = [];
    try {
      diagnostics = JSON.parse(callWasm(() => wasm.check_draft(source)));
    } catch {}
    box.textContent = diagnostics.length
      ? diagnostics.map((entry) => entry.message).join("\n")
      : String(err);
    applyButton.disabled = true;
    updateRulesSuggestion();
    return false;
  }
}

function toggleRules(force) {
  const open = force ?? !rulesOpen;
  if (open === rulesOpen) return;
  rulesOpen = open;
  $("#rules-panel").hidden = !rulesOpen;
  $("#app").classList.toggle("editing", rulesOpen);
  $("#rules-btn").setAttribute("aria-expanded", String(rulesOpen));
  const article = document.querySelector("article");
  if (rulesOpen) {
    article.inert = true;
    clearStylePreview();
    const input = $("#rules-input");
    input.value = doc.template;
    previewTemplate = null;
    rulesPreview();
    input.focus({ preventScroll: true });
    const role = activeParaRole() ?? "Body";
    const offset = ruleOffset(input.value, role);
    input.setSelectionRange(offset, offset);
    const lines = input.value.slice(0, offset).split("\n").length - 1;
    const lineHeight = parseFloat(getComputedStyle(input).lineHeight) || 19;
    input.scrollTop = Math.max(0, lines * lineHeight - 60);
    updateRulesSuggestion();
  } else {
    article.inert = false;
    previewTemplate = null;
    $("#rules-suggestion").hidden = true;
    $("#rules-apply").disabled = false;
    refreshTemplate();
    render();
    if (activeParaId) focusParagraph(activeParaId, true);
  }
  requestAnimationFrame(fitScale);
}

function bindControls() {
  $("#bold-btn").addEventListener("click", () => toggleMark("bold"));
  $("#italic-btn").addEventListener("click", () => toggleMark("italic"));
  $("#underline-btn").addEventListener("click", () => toggleMark("underline"));
  $("#page-btn").addEventListener("click", cyclePage);
  $("#rules-btn").addEventListener("click", () => toggleRules());
  $("#undo-btn").addEventListener("click", undo);
  $("#redo-btn").addEventListener("click", redo);
  $("#print-btn").addEventListener("click", () => {
    saveNow();
    window.print();
  });
  $("#template-select").addEventListener("change", async (event) => {
    const value = event.target.value;
    event.target.value = "";
    await swapTemplate(value);
  });

  const rulesInput = $("#rules-input");
  rulesInput.addEventListener("input", () => {
    rulesPreview();
  });
  for (const eventName of ["keyup", "click", "select", "focus"]) {
    rulesInput.addEventListener(eventName, () => updateRulesSuggestion());
  }
  rulesInput.addEventListener("keydown", (event) => {
    if (event.key === "Tab") {
      event.preventDefault();
      const value = rulesInput.value;
      const cursor = utf16ToByte(value, rulesInput.selectionStart);
      let result;
      try {
        result = JSON.parse(callWasm(() => wasm.assist_complete_at(value, cursor)));
      } catch (err) {
        showError(String(err));
        return;
      }
      if (result.replacement) {
        const from = byteToUtf16(value, result.replacement.from);
        const to = byteToUtf16(value, result.replacement.to);
        rulesInput.value =
          value.slice(0, from) + result.replacement.text + value.slice(to);
        let position = from + result.replacement.text.length;
        if (result.kind === "block" || result.kind === "page") {
          const inside = result.replacement.text.indexOf("\n");
          if (inside >= 0) position = from + inside + 3;
        }
        rulesInput.selectionStart = rulesInput.selectionEnd = position;
      } else {
        const from = rulesInput.selectionStart;
        const to = rulesInput.selectionEnd;
        rulesInput.value = value.slice(0, from) + "  " + value.slice(to);
        rulesInput.selectionStart = rulesInput.selectionEnd = from + 2;
      }
      rulesPreview();
    } else if (event.key === "Enter") {
      event.preventDefault();
      const value = rulesInput.value;
      const cursor = utf16ToByte(value, rulesInput.selectionStart);
      let replacement = null;
      try {
        replacement = JSON.parse(callWasm(() => wasm.assist_enter_at(value, cursor)));
      } catch {}
      let nextValue = value;
      let position = rulesInput.selectionStart;
      if (replacement) {
        const from = byteToUtf16(value, replacement.from);
        const to = byteToUtf16(value, replacement.to);
        nextValue = value.slice(0, from) + replacement.text + value.slice(to);
        position = from + replacement.text.length;
      }
      const lineStart = nextValue.lastIndexOf("\n", position - 1) + 1;
      const linePrefix = nextValue.slice(lineStart, position);
      const indent = linePrefix.match(/^\s*/)?.[0] ?? "";
      const extra = linePrefix.trimEnd().endsWith("{") ? "  " : "";
      const insert = `\n${indent}${extra}`;
      rulesInput.value =
        nextValue.slice(0, position) + insert + nextValue.slice(position);
      rulesInput.selectionStart = rulesInput.selectionEnd = position + insert.length;
      rulesPreview();
    } else if (event.key === "Escape") {
      event.preventDefault();
      toggleRules(false);
    }
  });
  $("#rules-apply").addEventListener("click", () => {
    if (!rulesPreview()) return;
    const source = rulesInput.value;
    try {
      const json = callWasm(() => wasm.apply_template(JSON.stringify(doc), source));
      previewTemplate = null;
      applyResult(json);
      toggleRules(false);
    } catch (err) {
      showError(String(err));
    }
  });
  $("#rules-cancel").addEventListener("click", () => toggleRules(false));
  $("#rules-defaults").addEventListener("click", () => {
    rulesInput.value = wasm.default_template();
    rulesPreview();
    updateRulesSuggestion();
  });
  for (const button of document.querySelectorAll("aside button")) {
    button.addEventListener("mousedown", (event) => event.preventDefault());
  }

  document.addEventListener("paste", (event) => {
    const html = event.clipboardData?.getData("text/html") || "";
    const text = event.clipboardData?.getData("text/plain") || "";
    if (!html.toLowerCase().includes("<table") && !text.includes("\t")) return;
    event.preventDefault();
    const afterId =
      activeBlockId ?? activeParaId ?? doc.blocks[doc.blocks.length - 1]?.id;
    if (!afterId) return;
    try {
      const json = callWasm(() =>
        wasm.insert_table(JSON.stringify(doc), afterId, text, html),
      );
      applyResult(json);
    } catch (err) {
      showError(String(err));
    }
  });

  document.addEventListener("selectionchange", () => {
    const selection = window.getSelection();
    if (!selection || !selection.rangeCount) return;
    const element = closestPara(selection.anchorNode);
    if (element && element.dataset.id !== activeParaId) {
      activeParaId = element.dataset.id;
      activeBlockId = element.dataset.block ?? element.dataset.id;
      updateActiveStyle();
    }
  });

  document.addEventListener("keydown", (event) => {
    const inTextarea = event.target?.tagName === "TEXTAREA";
    const mod = event.ctrlKey || event.metaKey;
    if (event.key === "Escape") {
      if (rulesOpen) {
        event.preventDefault();
        toggleRules(false);
        return;
      }
      clearStylePreview();
      return;
    }
    if (event.altKey && /^[1-9]$/.test(event.key) && !inTextarea) {
      event.preventDefault();
      const style = templateInfo.styles[Number(event.key) - 1];
      if (style) applyStyle(style.name);
    } else if (event.altKey && event.key.toLowerCase() === "p" && !inTextarea) {
      event.preventDefault();
      cyclePage();
    } else if (mod && !inTextarea && ["b", "i", "u"].includes(event.key.toLowerCase())) {
      event.preventDefault();
      const kind = event.key.toLowerCase() === "b" ? "bold" : event.key.toLowerCase() === "i" ? "italic" : "underline";
      toggleMark(kind);
    } else if (mod && event.key.toLowerCase() === "s") {
      event.preventDefault();
      saveNow();
    } else if (mod && event.key.toLowerCase() === "z" && !inTextarea) {
      event.preventDefault();
      if (event.shiftKey) redo();
      else undo();
    } else if (mod && event.key.toLowerCase() === "y" && !inTextarea) {
      event.preventDefault();
      redo();
    }
  });

  window.addEventListener("resize", fitScale);
  window.addEventListener("beforeprint", () => {
    for (const frame of document.querySelectorAll(".sheet-frame")) {
      frame.style.width = `${frame.dataset.width}px`;
      frame.style.height = `${frame.dataset.height}px`;
      frame.querySelector(".sheet").style.transform = "";
    }
  });
  window.addEventListener("afterprint", fitScale);
}

async function start() {
  const templateStyle = document.createElement("style");
  templateStyle.id = "template-css";
  document.head.appendChild(templateStyle);
  const printStyle = document.createElement("style");
  printStyle.id = "print-css";
  document.head.appendChild(printStyle);

  try {
    const json = await loadInitialDoc();
    validateDocJson(json);
    doc = JSON.parse(json);
  } catch (err) {
    const template = wasm.default_template();
    doc = {
      version: 2,
      template,
      blocks: [
        { type: "paragraph", id: "p1", role: "Title", text: "Untitled report" },
        { type: "paragraph", id: "p2", role: "Body", text: "Start writing…" },
      ],
      marks: [],
    };
  }
  bindControls();
  afterChange();
}

await init();
await start();
