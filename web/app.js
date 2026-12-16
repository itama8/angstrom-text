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
//
// The whole report is one editing surface: `#sheets` is the only prose
// contenteditable, so native selection runs across paragraphs and sheets.
// Tables are contenteditable=false islands whose cells are their own editing
// hosts. Paragraph elements carry `data-id`; DOM points map to model points
// `{ id, offset }` (UTF-16 offsets) and back.
// ---------------------------------------------------------------------------

const EMPHASIS_TAGS = { bold: "strong", italic: "em", underline: "u" };
const TAG_KINDS = { STRONG: "bold", EM: "italic", U: "underline" };

function sheetsRoot() {
  return $("#sheets");
}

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

/** Text segments with the set of mark kinds covering each one. */
function markedSegments(text, marks) {
  const cuts = new Set([0, text.length]);
  for (const mark of marks) {
    cuts.add(Math.max(0, Math.min(text.length, mark.from)));
    cuts.add(Math.max(0, Math.min(text.length, mark.to)));
  }
  const points = [...cuts].sort((a, b) => a - b);
  const segments = [];
  for (let index = 1; index < points.length; index += 1) {
    const start = points[index - 1];
    const end = points[index];
    if (end <= start) continue;
    const kinds = [];
    for (const mark of marks) {
      if (mark.from <= start && mark.to >= end && !kinds.includes(mark.kind)) kinds.push(mark.kind);
    }
    segments.push({ text: text.slice(start, end), kinds });
  }
  return segments;
}

function renderMarkedText(container, text, marks) {
  for (const segment of markedSegments(text, marks)) {
    let parent = container;
    for (const kind of ["bold", "italic", "underline"]) {
      if (segment.kinds.includes(kind)) {
        parent = parent.appendChild(document.createElement(EMPHASIS_TAGS[kind]));
      }
    }
    parent.appendChild(document.createTextNode(segment.text));
  }
}

function proseMarks(block) {
  const flow = doc.blocks.filter((entry) => entry.type === "paragraph");
  return localMarksForParagraph(block.id, block.text, flow);
}

function fillParagraph(element, block) {
  element.textContent = "";
  renderMarkedText(element, block.text, proseMarks(block));
  // An empty block needs a <br> so the caret can sit in it.
  if (!block.text) element.appendChild(document.createElement("br"));
}

/** Signature of the DOM's emphasis structure, to detect drift after typing. */
function domSignature(element) {
  const parts = [];
  const walker = document.createTreeWalker(element, NodeFilter.SHOW_TEXT);
  while (walker.nextNode()) {
    const node = walker.currentNode;
    if (!node.nodeValue) continue;
    const kinds = new Set();
    for (let parent = node.parentElement; parent && parent !== element; parent = parent.parentElement) {
      const kind = TAG_KINDS[parent.tagName];
      if (kind) kinds.add(kind);
      else return null;
    }
    const key = ["bold", "italic", "underline"].filter((kind) => kinds.has(kind)).join("+");
    const last = parts[parts.length - 1];
    if (last && last.key === key) last.length += node.nodeValue.length;
    else parts.push({ key, length: node.nodeValue.length });
  }
  return parts.map((part) => `${part.key}:${part.length}`).join("|");
}

function modelSignature(block) {
  const parts = [];
  for (const segment of markedSegments(block.text, proseMarks(block))) {
    const key = ["bold", "italic", "underline"].filter((kind) => segment.kinds.includes(kind)).join("+");
    const last = parts[parts.length - 1];
    if (last && last.key === key) last.length += segment.text.length;
    else parts.push({ key, length: segment.text.length });
  }
  return parts.map((part) => `${part.key}:${part.length}`).join("|");
}

function buildParagraphElement(block) {
  const element = document.createElement("div");
  element.className = `para role-${block.role}`;
  element.dataset.id = block.id;
  element.dataset.block = block.id;
  element.dataset.role = block.role;
  const marker = markers.get(block.id);
  if (marker) element.dataset.marker = marker;
  fillParagraph(element, block);
  return element;
}

function buildTableElement(block, editable) {
  const wrapper = document.createElement("div");
  wrapper.className = "table-block";
  wrapper.dataset.block = block.id;
  if (editable) wrapper.contentEditable = "false";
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
      editableDiv.dataset.table = block.id;
      editableDiv.dataset.row = rowIndex;
      editableDiv.dataset.col = columnIndex;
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
  if (!element.isConnected) return;
  try {
    const text = element.innerText.replace(/\r/g, "").replace(/\n$/, "");
    const cell = findCell(tableId, row, column);
    const current = cell?.paragraphs.map((paragraph) => paragraph.text).join("\n");
    if (current === text && cell.paragraphs.length === text.split("\n").length) return;
    const json = callWasm(() => wasm.set_cell(JSON.stringify(doc), tableId, row, column, text));
    doc = JSON.parse(json);
    scheduleSave();
    updateTelemetry();
  } catch (err) {
    showError(String(err));
  }
}

function buildBlockElement(block, { editable }) {
  if (block.type === "paragraph") return buildParagraphElement(block);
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

function computeFlow() {
  const measured = measureBlocks();
  try {
    return JSON.parse(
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
    return { pages: [{ block: 0, offset: 0, used: 0, name: null }], pending: null };
  }
}

function pageKey(state) {
  return (state?.pages ?? [])
    .filter(Boolean)
    .map((page) => `${page.block}:${page.name ?? ""}`)
    .join(",");
}

function editorHasFocus() {
  const active = document.activeElement;
  return Boolean(active && sheetsRoot().contains(active));
}

function render() {
  refreshMarkers();
  if (!pendingSelection && editorHasFocus()) pendingSelection = selectionSnapshot();
  const state = computeFlow();
  flowState = state;
  renderSheets(state);
  updateTelemetry();
}

function renderSheets(state) {
  const pages = (state.pages ?? []).filter(Boolean);
  if (!pages.length) pages.push({ block: 0, offset: 0, used: 0, name: null });
  const sheetsElement = sheetsRoot();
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
  if (pendingSelection) {
    const snapshot = pendingSelection;
    pendingSelection = null;
    restoreSelection(snapshot);
  }
}

function fitScale() {
  const article = document.querySelector("article");
  const sheets = sheetsRoot();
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

// ---------------------------------------------------------------------------
// Selection model: DOM points <-> { id, offset }
// ---------------------------------------------------------------------------

function closestPara(node) {
  if (!node) return null;
  const element = node.nodeType === 1 ? node : node.parentElement;
  return element?.closest(".para[data-id]") ?? null;
}

function closestCell(node) {
  if (!node) return null;
  const element = node.nodeType === 1 ? node : node.parentElement;
  return element?.closest(".cell-edit") ?? null;
}

function paraElement(id) {
  return sheetsRoot().querySelector(`.para[data-id="${cssEscape(id)}"]`);
}

function offsetAt(element, container, offset) {
  const range = document.createRange();
  range.selectNodeContents(element);
  try {
    range.setEnd(container, offset);
  } catch {
    return 0;
  }
  return range.toString().length;
}

/** DOM position for a linear text offset inside `element`. */
function textPointIn(element, offset) {
  const walker = document.createTreeWalker(element, NodeFilter.SHOW_TEXT);
  let position = 0;
  let last = null;
  while (walker.nextNode()) {
    const node = walker.currentNode;
    const length = node.nodeValue.length;
    if (offset <= position + length) return { node, offset: Math.max(0, offset - position) };
    position += length;
    last = node;
  }
  if (last) return { node: last, offset: last.nodeValue.length };
  return { node: element, offset: 0 };
}

let blockOrderCache = null;
function blockOrder() {
  if (!blockOrderCache || blockOrderCache.doc !== doc) {
    const order = new Map();
    let ordinal = 0;
    for (const block of doc.blocks) {
      if (block.type === "paragraph") order.set(block.id, ordinal++);
      else {
        for (const row of block.rows) {
          for (const cell of row) {
            if (cell) for (const paragraph of cell.paragraphs) order.set(paragraph.id, ordinal++);
          }
        }
      }
    }
    blockOrderCache = { doc, order };
  }
  return blockOrderCache.order;
}

function comparePoints(a, b) {
  const order = blockOrder();
  return (order.get(a.id) ?? 0) - (order.get(b.id) ?? 0) || a.offset - b.offset;
}

/**
 * Map a DOM boundary point to a prose model point. Points outside paragraphs
 * (sheet padding, between sheets, a selected table) snap forward to the next
 * paragraph start or backward to the previous paragraph end.
 */
function pointFromDom(container, offset, forward) {
  const root = sheetsRoot();
  const para = closestPara(container);
  if (para && root.contains(para)) {
    return { id: para.dataset.id, offset: offsetAt(para, container, offset) };
  }
  const paras = [...root.querySelectorAll(".para[data-id]")];
  if (!paras.length) return null;
  const probe = document.createRange();
  try {
    probe.setStart(container, offset);
  } catch {
    return null;
  }
  probe.collapse(true);
  let after = null;
  let before = null;
  for (const element of paras) {
    if (probe.comparePoint(element, 0) >= 0) {
      after = element;
      break;
    }
    before = element;
  }
  if (forward && after) return { id: after.dataset.id, offset: 0 };
  if (!forward && before) return { id: before.dataset.id, offset: before.textContent.length };
  const element = after ?? before;
  return { id: element.dataset.id, offset: after ? 0 : element.textContent.length };
}

/** The prose selection as model points, or `null` when not in the prose. */
function getModelSelection() {
  const selection = window.getSelection();
  if (!selection || !selection.rangeCount) return null;
  const root = sheetsRoot();
  if (!root.contains(selection.anchorNode) || !root.contains(selection.focusNode)) return null;
  if (closestCell(selection.anchorNode) || closestCell(selection.focusNode)) return null;
  const range = selection.getRangeAt(0);
  const from = pointFromDom(range.startContainer, range.startOffset, true);
  let to = pointFromDom(range.endContainer, range.endOffset, false);
  if (!from || !to) return null;
  if (comparePoints(from, to) > 0) to = { ...from };
  const tables = [];
  if (!range.collapsed) {
    for (const wrapper of root.querySelectorAll(".table-block")) {
      if (range.intersectsNode(wrapper)) tables.push(wrapper.dataset.block);
    }
  }
  const startIsAnchor =
    selection.anchorNode === range.startContainer && selection.anchorOffset === range.startOffset;
  return {
    from,
    to,
    collapsed: comparePoints(from, to) === 0,
    backward: !range.collapsed && !startIsAnchor,
    tables,
  };
}

function sameParagraph(selection) {
  return selection.from.id === selection.to.id;
}

/** Cell selection as model points inside one cell. */
function getCellSelection() {
  const selection = window.getSelection();
  if (!selection || !selection.rangeCount) return null;
  const cellElement = closestCell(selection.anchorNode);
  if (!cellElement || closestCell(selection.focusNode) !== cellElement) return null;
  const cell = findCell(
    cellElement.dataset.table,
    Number(cellElement.dataset.row),
    Number(cellElement.dataset.col),
  );
  if (!cell) return null;
  const range = selection.getRangeAt(0);
  const linear = (container, offset) => offsetAt(cellElement, container, offset);
  const toPoint = (position) => {
    let rest = position;
    for (const paragraph of cell.paragraphs) {
      if (rest <= paragraph.text.length) return { id: paragraph.id, offset: rest };
      rest -= paragraph.text.length + 1;
    }
    const last = cell.paragraphs[cell.paragraphs.length - 1];
    return { id: last.id, offset: last.text.length };
  };
  const start = linear(range.startContainer, range.startOffset);
  const end = linear(range.endContainer, range.endOffset);
  return {
    element: cellElement,
    table: cellElement.dataset.table,
    row: Number(cellElement.dataset.row),
    col: Number(cellElement.dataset.col),
    start,
    end,
    from: toPoint(start),
    to: toPoint(end),
    collapsed: start === end,
  };
}

/** Snapshot of the current selection that survives a re-render. */
function selectionSnapshot() {
  const cell = getCellSelection();
  if (cell) {
    return { cell: { table: cell.table, row: cell.row, col: cell.col, start: cell.start, end: cell.end } };
  }
  const selection = getModelSelection();
  if (!selection) return null;
  return selection.backward
    ? { anchor: selection.to, focus: selection.from }
    : { anchor: selection.from, focus: selection.to };
}

function clampPoint(point) {
  const block = findTopParagraph(point.id);
  if (!block) return null;
  return { id: point.id, offset: Math.max(0, Math.min(block.text.length, point.offset)) };
}

function domPointFor(point) {
  const element = paraElement(point.id);
  if (!element) return null;
  return textPointIn(element, point.offset);
}

function restoreSelection(snapshot, { scroll = true } = {}) {
  if (!snapshot) return;
  const selection = window.getSelection();
  if (snapshot.cell) {
    const { table, row, col, start, end } = snapshot.cell;
    const element = sheetsRoot().querySelector(
      `.cell-edit[data-table="${cssEscape(table)}"][data-row="${row}"][data-col="${col}"]`,
    );
    if (!element) return;
    element.focus({ preventScroll: true });
    const a = textPointIn(element, start);
    const b = textPointIn(element, end);
    selection.setBaseAndExtent(a.node, a.offset, b.node, b.offset);
    return;
  }
  const anchor = clampPoint(snapshot.anchor);
  const focus = clampPoint(snapshot.focus ?? snapshot.anchor);
  if (!anchor || !focus) return;
  const a = domPointFor(anchor);
  const b = domPointFor(focus);
  if (!a || !b) return;
  sheetsRoot().focus({ preventScroll: true });
  selection.setBaseAndExtent(a.node, a.offset, b.node, b.offset);
  if (scroll) {
    const element = paraElement(focus.id);
    const rect = element?.getBoundingClientRect();
    if (rect && (rect.bottom < 0 || rect.top > window.innerHeight)) {
      element.scrollIntoView({ block: "nearest" });
    }
  }
}

function setCaret(point) {
  pendingSelection = { anchor: point, focus: point };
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
// History
// ---------------------------------------------------------------------------

let typingGroup = null;
let selectionBeforeInput = null;
let nativeEditId = null;
let composing = false;
let idleTimer = null;
const dirtyParagraphs = new Set();

function pushHistory(json = JSON.stringify(doc), selection = selectionSnapshot()) {
  undoStack.push({ json, selection });
  if (undoStack.length > 100) undoStack.shift();
  redoStack = [];
}

function applyResult(json, { history = true, selection = undefined } = {}) {
  if (history) pushHistory();
  typingGroup = null;
  doc = JSON.parse(json);
  if (selection !== undefined) pendingSelection = selection;
  afterChange();
}

function afterChange() {
  refreshTemplate();
  render();
  scheduleSave();
  if (!rulesOpen) $("#rules-input").value = doc.template;
}

function undo() {
  if (!undoStack.length) return;
  flushNativeEdits();
  const entry = undoStack.pop();
  redoStack.push({ json: JSON.stringify(doc), selection: selectionSnapshot() });
  doc = JSON.parse(entry.json);
  typingGroup = null;
  pendingSelection = entry.selection;
  afterChange();
}

function redo() {
  if (!redoStack.length) return;
  flushNativeEdits();
  const entry = redoStack.pop();
  undoStack.push({ json: JSON.stringify(doc), selection: selectionSnapshot() });
  doc = JSON.parse(entry.json);
  typingGroup = null;
  pendingSelection = entry.selection;
  afterChange();
}

// ---------------------------------------------------------------------------
// Native typing inside one paragraph -> engine replace_range
// ---------------------------------------------------------------------------

function isHighSurrogate(code) {
  return code >= 0xd800 && code <= 0xdbff;
}

/** Sync one paragraph's text from the DOM into the model as a minimal edit. */
function syncParagraphFromDom(id) {
  const block = findTopParagraph(id);
  const element = paraElement(id);
  if (!block || !element) return false;
  const text = normalizeInlineText(element.textContent);
  const old = block.text;
  if (text === old) return false;
  let prefix = 0;
  const limit = Math.min(text.length, old.length);
  while (prefix < limit && text.charCodeAt(prefix) === old.charCodeAt(prefix)) prefix += 1;
  if (prefix > 0 && isHighSurrogate(old.charCodeAt(prefix - 1))) prefix -= 1;
  let suffix = 0;
  while (
    suffix < limit - prefix &&
    text.charCodeAt(text.length - 1 - suffix) === old.charCodeAt(old.length - 1 - suffix)
  ) {
    suffix += 1;
  }
  if (suffix > 0 && isHighSurrogate(old.charCodeAt(old.length - suffix - 1))) suffix -= 1;
  const inserted = text.slice(prefix, text.length - suffix);
  const now = performance.now();
  if (!typingGroup || typingGroup.id !== id || now - typingGroup.at > 1500) {
    pushHistory(JSON.stringify(doc), selectionBeforeInput ?? selectionSnapshot());
  }
  typingGroup = { id, at: now };
  try {
    doc = JSON.parse(
      callWasm(() =>
        wasm.replace_range(JSON.stringify(doc), id, prefix, id, old.length - suffix, inserted),
      ),
    );
  } catch {
    try {
      doc = JSON.parse(callWasm(() => wasm.set_paragraph_text(JSON.stringify(doc), id, text)));
    } catch (err) {
      showError(String(err));
      return false;
    }
  }
  dirtyParagraphs.add(id);
  return true;
}

function flushNativeEdits() {
  if (nativeEditId) syncParagraphFromDom(nativeEditId);
}

function scheduleIdle() {
  clearTimeout(idleTimer);
  idleTimer = setTimeout(idleSync, 320);
}

/**
 * After a typing pause: re-render paragraphs whose emphasis DOM drifted from
 * the model, and re-paginate if page breaks moved. Selection is preserved.
 */
function idleSync() {
  if (composing) {
    scheduleIdle();
    return;
  }
  const snapshot = editorHasFocus() ? selectionSnapshot() : null;
  let touched = false;
  for (const id of dirtyParagraphs) {
    const block = findTopParagraph(id);
    const element = paraElement(id);
    if (!block || !element) continue;
    const structural = [...element.childNodes].some(
      (node) => node.nodeType === 1 && !TAG_KINDS[node.tagName] && node.tagName !== "BR",
    );
    if (structural || domSignature(element) !== modelSignature(block) ||
        (!block.text && !element.querySelector("br"))) {
      fillParagraph(element, block);
      touched = true;
    }
  }
  dirtyParagraphs.clear();
  const stray = [...sheetsRoot().querySelectorAll(".sheet")].some((sheet) =>
    [...sheet.childNodes].some(
      (node) => !(node.nodeType === 1 && (node.classList.contains("para") || node.classList.contains("table-block"))),
    ),
  );
  const state = computeFlow();
  if (stray || pageKey(state) !== pageKey(flowState)) {
    flowState = state;
    pendingSelection = snapshot;
    renderSheets(state);
    updateTelemetry();
    return;
  }
  flowState = state;
  if (touched && snapshot) restoreSelection(snapshot, { scroll: false });
}

// ---------------------------------------------------------------------------
// Structural edits
// ---------------------------------------------------------------------------

function nextRoleAfter(paragraph, offset) {
  if (offset === 0 && paragraph.text.length > 0) return paragraph.role;
  const style = templateInfo.styles.find((entry) => entry.name === paragraph.role);
  return style?.next ?? paragraph.role;
}

function removeBlocksJson(json, ids) {
  const next = JSON.parse(json);
  next.blocks = next.blocks.filter((block) => !ids.includes(block.id));
  const remaining = new Set();
  for (const block of next.blocks) {
    remaining.add(block.id);
    if (block.type === "table") {
      for (const row of block.rows) for (const cell of row) if (cell) for (const p of cell.paragraphs) remaining.add(p.id);
    }
  }
  next.marks = next.marks.filter((mark) => remaining.has(mark.from.id) && remaining.has(mark.to.id));
  const out = JSON.stringify(next);
  callWasm(() => wasm.validate_document(out));
  return out;
}

/** Replace the prose selection with `text` (which may contain line breaks). */
function replaceSelection(selection, text) {
  flushNativeEdits();
  const lines = text.replace(/\r/g, "").split("\n");
  const kept = lines.length > 1 ? lines.filter((line) => line.trim() !== "") : lines;
  if (!kept.length) kept.push("");
  try {
    let json = JSON.stringify(doc);
    const { from, to } = selection;
    if (selection.collapsed && selection.tables.length) {
      json = removeBlocksJson(json, selection.tables);
    } else {
      json = callWasm(() => wasm.replace_range(json, from.id, from.offset, to.id, to.offset, ""));
    }
    let caret = { ...from };
    kept.forEach((line, index) => {
      if (index > 0) {
        const current = JSON.parse(json).blocks.find((block) => block.id === caret.id);
        const role = nextRoleAfter(current, caret.offset);
        const ids = collectIds();
        let counter = ids.size + 1;
        while (ids.has(`p${counter}`) || JSON.parse(json).blocks.some((b) => b.id === `p${counter}`)) counter += 1;
        const newId = `p${counter}`;
        json = callWasm(() => wasm.split_paragraph(json, caret.id, caret.offset, newId, role));
        caret = { id: newId, offset: 0 };
      }
      const clean = normalizeInlineText(line);
      if (clean) {
        json = callWasm(() =>
          wasm.replace_range(json, caret.id, caret.offset, caret.id, caret.offset, clean),
        );
        caret = { id: caret.id, offset: caret.offset + clean.length };
      }
    });
    applyResult(json, { selection: { anchor: caret, focus: caret } });
  } catch (err) {
    showError(String(err));
  }
}

function splitAtSelection(selection) {
  flushNativeEdits();
  try {
    let json = JSON.stringify(doc);
    const { from, to } = selection;
    if (!selection.collapsed) {
      json = callWasm(() => wasm.replace_range(json, from.id, from.offset, to.id, to.offset, ""));
    }
    const paragraph = JSON.parse(json).blocks.find((block) => block.id === from.id);
    const role = nextRoleAfter(paragraph, from.offset);
    const newId = nextId("p");
    json = callWasm(() => wasm.split_paragraph(json, from.id, from.offset, newId, role));
    const caret = { id: newId, offset: 0 };
    applyResult(json, { selection: { anchor: caret, focus: caret } });
  } catch (err) {
    showError(String(err));
  }
}

function mergeWithNeighbour(id, backward) {
  flushNativeEdits();
  const index = doc.blocks.findIndex((block) => block.id === id);
  const current = doc.blocks[index];
  const neighbour = doc.blocks[backward ? index - 1 : index + 1];
  if (!current || !neighbour) return;
  try {
    if (neighbour.type === "paragraph") {
      const [first, second] = backward ? [neighbour, current] : [current, neighbour];
      const caret = { id: first.id, offset: first.text.length };
      const json = callWasm(() =>
        wasm.replace_range(JSON.stringify(doc), first.id, first.text.length, second.id, 0, ""),
      );
      applyResult(json, { selection: { anchor: caret, focus: caret } });
    } else if (!current.text && doc.blocks.length > 1) {
      const json = removeBlocksJson(JSON.stringify(doc), [id]);
      const target =
        doc.blocks.slice(index + 1).find((block) => block.type === "paragraph") ??
        [...doc.blocks.slice(0, index)].reverse().find((block) => block.type === "paragraph");
      const caret = target ? { id: target.id, offset: backward ? 0 : 0 } : null;
      applyResult(json, { selection: caret ? { anchor: caret, focus: caret } : null });
    }
  } catch (err) {
    showError(String(err));
  }
}

const BACKWARD_DELETES = new Set([
  "deleteContentBackward",
  "deleteWordBackward",
  "deleteSoftLineBackward",
  "deleteHardLineBackward",
]);
const FORWARD_DELETES = new Set([
  "deleteContentForward",
  "deleteWordForward",
  "deleteSoftLineForward",
  "deleteHardLineForward",
]);

function handleBeforeInput(event) {
  if (closestCell(event.target)) return;
  const type = event.inputType;
  if (type === "historyUndo" || type === "historyRedo") {
    event.preventDefault();
    if (type === "historyUndo") undo();
    else redo();
    return;
  }
  if (type === "formatBold" || type === "formatItalic" || type === "formatUnderline") {
    event.preventDefault();
    toggleMark(type.slice(6).toLowerCase());
    return;
  }
  const selection = getModelSelection();
  if (!selection) {
    event.preventDefault();
    return;
  }
  selectionBeforeInput = selectionSnapshot();
  const native = () => {
    if (nativeEditId && nativeEditId !== selection.from.id) flushNativeEdits();
    nativeEditId = selection.from.id;
  };
  if (type === "insertParagraph" || type === "insertLineBreak") {
    event.preventDefault();
    splitAtSelection(selection);
  } else if (type === "insertText" || type === "insertReplacementText") {
    if (sameParagraph(selection) && !selection.tables.length) return native();
    event.preventDefault();
    const data = event.data ?? event.dataTransfer?.getData("text/plain") ?? "";
    replaceSelection(selection, data);
  } else if (type === "insertCompositionText") {
    native();
  } else if (BACKWARD_DELETES.has(type) || FORWARD_DELETES.has(type) || type === "deleteContent") {
    if (!selection.collapsed || selection.tables.length) {
      if (sameParagraph(selection) && !selection.tables.length) return native();
      event.preventDefault();
      replaceSelection(selection, "");
      return;
    }
    const block = findTopParagraph(selection.from.id);
    const length = block?.text.length ?? 0;
    if (BACKWARD_DELETES.has(type) && selection.from.offset === 0) {
      event.preventDefault();
      mergeWithNeighbour(selection.from.id, true);
    } else if (FORWARD_DELETES.has(type) && selection.from.offset >= length) {
      event.preventDefault();
      mergeWithNeighbour(selection.from.id, false);
    } else {
      native();
    }
  } else {
    // Paste, drop, cut, and rich formatting commands are handled explicitly.
    event.preventDefault();
  }
}

function handleNativeInput(event) {
  if (closestCell(event.target)) return;
  const id = nativeEditId ?? closestPara(window.getSelection()?.anchorNode)?.dataset.id;
  if (id) syncParagraphFromDom(id);
  scheduleSave();
  updateTelemetry();
  scheduleIdle();
}

function selectedPlainText(selection) {
  const parts = [];
  const order = doc.blocks;
  const start = order.findIndex((block) => block.id === selection.from.id);
  const end = order.findIndex((block) => block.id === selection.to.id);
  for (let index = start; index <= end; index += 1) {
    const block = order[index];
    if (block.type !== "paragraph") {
      parts.push(
        block.rows
          .map((row) => row.filter(Boolean).map((cell) => cell.paragraphs.map((p) => p.text).join(" ")).join("\t"))
          .join("\n"),
      );
      continue;
    }
    const from = block.id === selection.from.id ? selection.from.offset : 0;
    const to = block.id === selection.to.id ? selection.to.offset : block.text.length;
    parts.push(block.text.slice(from, to));
  }
  return parts.join("\n");
}

function handleCopy(event, cut) {
  if (closestCell(event.target)) return;
  flushNativeEdits();
  const selection = getModelSelection();
  if (!selection || selection.collapsed) return;
  event.preventDefault();
  const range = window.getSelection().getRangeAt(0);
  const holder = document.createElement("div");
  holder.appendChild(range.cloneContents());
  for (const node of holder.querySelectorAll("[contenteditable]")) node.removeAttribute("contenteditable");
  event.clipboardData.setData("text/plain", selectedPlainText(selection));
  event.clipboardData.setData("text/html", holder.innerHTML);
  if (cut) replaceSelection(selection, "");
}

function handlePaste(event) {
  if (event.target?.tagName === "TEXTAREA") return;
  const html = event.clipboardData?.getData("text/html") || "";
  const text = event.clipboardData?.getData("text/plain") || "";
  const inCell = closestCell(event.target);
  const inEditor = sheetsRoot().contains(event.target);
  if (html.toLowerCase().includes("<table") || text.includes("\t")) {
    event.preventDefault();
    flushNativeEdits();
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
    return;
  }
  if (inCell) {
    event.preventDefault();
    document.execCommand("insertText", false, text);
    return;
  }
  if (!inEditor) return;
  event.preventDefault();
  const selection = getModelSelection();
  if (selection) replaceSelection(selection, text);
}

// ---------------------------------------------------------------------------
// Operations
// ---------------------------------------------------------------------------

function selectedTopParagraphIds() {
  const selection = getModelSelection();
  if (!selection || selection.collapsed) return [];
  const startIndex = doc.blocks.findIndex((block) => block.id === selection.from.id);
  const endIndex = doc.blocks.findIndex((block) => block.id === selection.to.id);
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
    const ids = selectedTopParagraphIds();
    if (!ids.length) return;
    clearStylePreview();
    previewedStyle = [];
    for (const id of ids) {
      const element = paraElement(id);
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
  flushNativeEdits();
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
    applyResult(json, { selection: selectionSnapshot() });
  } catch (err) {
    showError(String(err));
  }
}

function cyclePage() {
  flushNativeEdits();
  const selection = getModelSelection();
  let firstId;
  let lastId;
  if (selection && !selection.collapsed) {
    firstId = selection.from.id;
    lastId = selection.to.id;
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
    applyResult(json, { selection: selectionSnapshot() });
  } catch (err) {
    showError(String(err));
  }
}

async function swapTemplate(name) {
  if (!name) return;
  flushNativeEdits();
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

/** The current selection range for marks: prose or inside one cell. */
function markRange() {
  const cell = getCellSelection();
  if (cell) return cell.collapsed ? null : { from: cell.from, to: cell.to, cell };
  const selection = getModelSelection();
  if (!selection || selection.collapsed) return null;
  return { from: selection.from, to: selection.to };
}

function isMarkActive(kind, range) {
  if (!range) return false;
  return doc.marks.some(
    (mark) =>
      mark.kind === kind &&
      comparePoints(mark.from, range.from) <= 0 &&
      comparePoints(mark.to, range.to) >= 0,
  );
}

function toggleMark(kind) {
  flushNativeEdits();
  const cell = getCellSelection();
  if (cell) commitCell(cell.table, cell.row, cell.col, cell.element);
  const range = markRange();
  if (!range) return;
  const snapshot = selectionSnapshot();
  try {
    const json = callWasm(() =>
      wasm.toggle_mark(
        JSON.stringify(doc),
        range.from.id,
        range.from.offset,
        range.to.id,
        range.to.offset,
        kind,
      ),
    );
    applyResult(json, { selection: snapshot });
  } catch (err) {
    showError(String(err));
  }
}

// ---------------------------------------------------------------------------
// Floating selection toolbar: shown near a non-empty selection, hidden on
// collapse, scroll, Escape, and while a mouse drag is still selecting.
// ---------------------------------------------------------------------------

let barFrame = null;
let pointerSelecting = false;
let barSuppressedFor = null;
let barScrollTimer = null;

function selectionKey() {
  const selection = window.getSelection();
  if (!selection || !selection.rangeCount) return "";
  return `${selection.anchorOffset}:${selection.focusOffset}:${selection.toString().length}`;
}

function hideSelectionBar() {
  const bar = $("#selection-bar");
  if (bar) bar.hidden = true;
}

function scheduleSelectionBar() {
  if (barFrame !== null) return;
  barFrame = requestAnimationFrame(() => {
    barFrame = null;
    updateSelectionBar();
  });
}

function updateSelectionBar() {
  const bar = $("#selection-bar");
  if (rulesOpen || pointerSelecting) return hideSelectionBar();
  const range = markRange();
  if (!range) {
    barSuppressedFor = null;
    return hideSelectionBar();
  }
  if (barSuppressedFor && barSuppressedFor === selectionKey()) return hideSelectionBar();
  barSuppressedFor = null;
  const domRange = window.getSelection().getRangeAt(0);
  const rects = [...domRange.getClientRects()].filter(
    (rect) => rect.width > 0 && rect.bottom > 0 && rect.top < window.innerHeight,
  );
  if (!rects.length) return hideSelectionBar();
  const left = Math.min(...rects.map((rect) => rect.left));
  const right = Math.max(...rects.map((rect) => rect.right));
  const top = Math.min(...rects.map((rect) => rect.top));
  const bottom = Math.max(...rects.map((rect) => rect.bottom));
  for (const button of bar.querySelectorAll("[data-mark]")) {
    button.setAttribute("aria-pressed", String(isMarkActive(button.dataset.mark, range)));
  }
  bar.querySelector("[data-action=page]").hidden = Boolean(range.cell);
  bar.hidden = false;
  const width = bar.offsetWidth;
  const height = bar.offsetHeight;
  const coarse = window.matchMedia("(pointer: coarse)").matches;
  let y = coarse ? bottom + 12 : top - height - 8;
  if (y < 8) y = Math.min(bottom + 8, window.innerHeight - height - 8);
  if (y + height > window.innerHeight - 8) y = Math.max(8, top - height - 8);
  const x = Math.max(8, Math.min(window.innerWidth - width - 8, (left + right) / 2 - width / 2));
  bar.style.left = `${Math.round(x)}px`;
  bar.style.top = `${Math.round(y)}px`;
}

function bindSelectionBar() {
  const bar = $("#selection-bar");
  bar.addEventListener("pointerdown", (event) => event.preventDefault());
  bar.addEventListener("mousedown", (event) => event.preventDefault());
  bar.addEventListener("click", (event) => {
    const button = event.target.closest("button");
    if (!button) return;
    event.preventDefault();
    if (button.dataset.mark) toggleMark(button.dataset.mark);
    else if (button.dataset.action === "page") cyclePage();
    scheduleSelectionBar();
  });
  const root = sheetsRoot();
  root.addEventListener("pointerdown", (event) => {
    if (event.pointerType === "mouse" && event.button === 0) {
      pointerSelecting = true;
      hideSelectionBar();
    }
  });
  window.addEventListener("pointerup", () => {
    if (!pointerSelecting) return;
    pointerSelecting = false;
    scheduleSelectionBar();
  });
  window.addEventListener("pointercancel", () => {
    pointerSelecting = false;
  });
  const onScroll = () => {
    hideSelectionBar();
    clearTimeout(barScrollTimer);
    barScrollTimer = setTimeout(scheduleSelectionBar, 220);
  };
  window.addEventListener("scroll", onScroll, { passive: true, capture: true });
  window.addEventListener("resize", scheduleSelectionBar);
}

// ---------------------------------------------------------------------------
// Rules panel: live preview, diagnostics, and typesetting assist
// ---------------------------------------------------------------------------

function utf16ToByte(text, index) {
  return encoder.encode(text.slice(0, index)).length;
}

function byteToUtf16(text, byteIndex) {
  let bytes = 0;
  let index = 0;
  for (const ch of text) {
    if (bytes >= byteIndex) break;
    bytes += encoder.encode(ch).length;
    index += ch.length;
  }
  return index;
}

function ruleOffset(source, role) {
  const escaped = role.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");
  const match = new RegExp(`(?:^|\\})\\s*${escaped}\\s*\\{`).exec(source);
  if (!match) return 0;
  return match.index + match[0].indexOf(role);
}

let currentAssist = null;
const ASSIST_LABELS = {
  declaration: "declaration",
  property: "property",
  value: "value",
  fix: "fix",
  block: "new rule",
  page: "page rule",
};

function compactSuggestion(text) {
  return text.replace(/\n\s*\n/g, " … ").replace(/\n\s*/g, " ").trim();
}

/** Ask the engine for a completion at the textarea caret. */
function computeAssist() {
  const input = $("#rules-input");
  if (input.selectionStart !== input.selectionEnd) return null;
  const value = input.value;
  const cursor = input.selectionStart;
  let result = null;
  try {
    result = JSON.parse(callWasm(() => wasm.assist_complete_at(value, utf16ToByte(value, cursor))));
  } catch {
    return null;
  }
  if (!result?.replacement) return null;
  return {
    kind: result.kind,
    from: byteToUtf16(value, result.replacement.from),
    to: byteToUtf16(value, result.replacement.to),
    text: result.replacement.text,
    alternatives: result.alternatives ?? [],
    value,
    cursor,
  };
}

function ghostSuffix(assist) {
  const typed = assist.value.slice(assist.from, assist.cursor);
  const text = assist.text;
  if (text.toLowerCase().startsWith(typed.toLowerCase())) return text.slice(typed.length);
  const typedTrim = typed.trimStart();
  const textTrim = text.trimStart();
  if (typedTrim && textTrim.toLowerCase().startsWith(typedTrim.toLowerCase())) {
    return textTrim.slice(typedTrim.length);
  }
  return `  → ${compactSuggestion(text)}`;
}

function updateGhost() {
  const input = $("#rules-input");
  const ghost = $("#rules-ghost");
  const assist = currentAssist;
  const value = input.value;
  const lineEnd = value.indexOf("\n", input.selectionStart);
  const rest = value.slice(input.selectionStart, lineEnd < 0 ? value.length : lineEnd);
  if (!rulesOpen || !assist || rest.trim() !== "" || document.activeElement !== input) {
    ghost.hidden = true;
    return;
  }
  let suffix = ghostSuffix(assist);
  const newline = suffix.indexOf("\n");
  if (newline >= 0) suffix = `${suffix.slice(0, newline)} …`;
  if (!suffix) {
    ghost.hidden = true;
    return;
  }
  ghost.innerHTML = `${escapeHtml(value.slice(0, input.selectionStart))}<span class="ghost-text">${escapeHtml(suffix)}</span>`;
  ghost.style.width = `${input.clientWidth}px`;
  ghost.style.height = `${input.clientHeight}px`;
  ghost.hidden = false;
  ghost.scrollTop = input.scrollTop;
}

function updateRulesSuggestion() {
  const box = $("#rules-suggestion");
  if (!rulesOpen) {
    box.hidden = true;
    $("#rules-ghost").hidden = true;
    currentAssist = null;
    return;
  }
  currentAssist = computeAssist();
  updateGhost();
  if (!currentAssist) {
    box.hidden = true;
    return;
  }
  const label = ASSIST_LABELS[currentAssist.kind] ?? currentAssist.kind;
  let html = `<button type="button" class="suggest primary-suggest" data-index="-1"><kbd>Tab</kbd> <span class="ghost">${escapeHtml(compactSuggestion(currentAssist.text))}</span></button><span class="kind">${escapeHtml(label)}</span>`;
  if (currentAssist.alternatives.length) {
    html += `<div class="alts">${currentAssist.alternatives
      .map(
        (alternative, index) =>
          `<button type="button" class="suggest" data-index="${index}">${escapeHtml(compactSuggestion(alternative))}</button>`,
      )
      .join("")}</div>`;
  }
  box.innerHTML = html;
  box.hidden = false;
}

/** Replace `from..to` in the textarea, keeping native undo where possible. */
function replaceInRules(from, to, text, caret = from + text.length) {
  const input = $("#rules-input");
  input.focus({ preventScroll: true });
  input.setSelectionRange(from, to);
  let done = false;
  try {
    done = document.execCommand("insertText", false, text);
  } catch {}
  if (!done || input.value.slice(from, from + text.length) !== text) {
    input.setRangeText(text, from, to, "end");
    input.dispatchEvent(new Event("input"));
  }
  input.setSelectionRange(caret, caret);
}

function acceptAssist(assist, alternativeIndex = -1) {
  const text = alternativeIndex >= 0 ? assist.alternatives[alternativeIndex] : assist.text;
  let caret = assist.from + text.length;
  if (assist.kind === "block" || assist.kind === "page") {
    const blank = text.indexOf("{\n  \n}");
    const firstLine = text.indexOf("\n");
    if (blank >= 0) caret = assist.from + blank + 4;
    else if (firstLine >= 0) caret = assist.from + text.length - 1;
  }
  replaceInRules(assist.from, assist.to, text, caret);
  rulesPreview();
}

const AUTO_PAIRS = { "{": "}", "(": ")", "[": "]", '"': '"', "'": "'" };
const CLOSERS = new Set(["}", ")", "]"]);
const PAIR_BEFORE = /^[\s)\]};:,]?$/;

/** Auto-close brackets and quotes; returns true when the key was handled. */
function handleAutoClose(event, input) {
  if (event.ctrlKey || event.metaKey || event.altKey || event.isComposing) return false;
  const { selectionStart: start, selectionEnd: end, value } = input;
  const key = event.key;
  const next = value[end] ?? "";
  const prev = value[start - 1] ?? "";
  if (key === "Backspace") {
    if (start === end && AUTO_PAIRS[prev] && AUTO_PAIRS[prev] === next) {
      replaceInRules(start - 1, start + 1, "", start - 1);
      return true;
    }
    return false;
  }
  if (AUTO_PAIRS[key] && start !== end) {
    const inner = value.slice(start, end);
    replaceInRules(start, end, key + inner + AUTO_PAIRS[key], start + 1);
    input.setSelectionRange(start + 1, start + 1 + inner.length);
    return true;
  }
  if (start !== end) return false;
  if ((CLOSERS.has(key) || key === '"' || key === "'") && next === key) {
    input.setSelectionRange(start + 1, start + 1);
    return true;
  }
  if (key === "}") {
    const lineStart = value.lastIndexOf("\n", start - 1) + 1;
    const prefix = value.slice(lineStart, start);
    if (prefix.length >= 2 && prefix.trim() === "") {
      replaceInRules(start - 2, start, "}", start - 1);
      return true;
    }
    return false;
  }
  if (!AUTO_PAIRS[key]) return false;
  if ((key === '"' || key === "'") && /[\w]/.test(prev)) return false;
  if (!PAIR_BEFORE.test(next)) return false;
  replaceInRules(start, end, key + AUTO_PAIRS[key], start + 1);
  return true;
}

function handleRulesEnter(input) {
  const value = input.value;
  const position = input.selectionStart;
  let replacement = null;
  try {
    replacement = JSON.parse(callWasm(() => wasm.assist_enter_at(value, utf16ToByte(value, position))));
  } catch {}
  let from = position;
  let head = "";
  if (replacement) {
    from = byteToUtf16(value, replacement.from);
    head = replacement.text;
  }
  const end = input.selectionEnd;
  const formatted = value.slice(0, from) + head;
  const lineStart = formatted.lastIndexOf("\n") + 1;
  const linePrefix = formatted.slice(lineStart);
  const indent = linePrefix.match(/^\s*/)?.[0] ?? "";
  const opens = linePrefix.trimEnd().endsWith("{");
  const closing = value.slice(end).match(/^[ \t]*\}/);
  let insert;
  let caretOffset;
  if (opens && closing) {
    insert = `${head}\n${indent}  \n${indent}`;
    caretOffset = head.length + indent.length + 3;
    replaceInRules(from, end + closing[0].length - 1, insert, from + caretOffset);
  } else {
    insert = `${head}\n${indent}${opens ? "  " : ""}`;
    replaceInRules(from, end, insert, from + insert.length);
  }
  rulesPreview();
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
      : `Keep typing — ${String(err)}`;
    applyButton.disabled = true;
    updateRulesSuggestion();
    return false;
  }
}

function toggleRules(force) {
  const open = force ?? !rulesOpen;
  if (open === rulesOpen) return;
  flushNativeEdits();
  rulesOpen = open;
  $("#rules-panel").hidden = !rulesOpen;
  $("#app").classList.toggle("editing", rulesOpen);
  $("#rules-btn").setAttribute("aria-expanded", String(rulesOpen));
  const article = document.querySelector("article");
  hideSelectionBar();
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
    $("#rules-ghost").hidden = true;
    $("#rules-apply").disabled = false;
    refreshTemplate();
    if (activeParaId) {
      const block = findTopParagraph(activeParaId);
      if (block) setCaret({ id: activeParaId, offset: block.text.length });
    }
    render();
  }
  requestAnimationFrame(fitScale);
}

function bindRules() {
  const rulesInput = $("#rules-input");
  rulesInput.addEventListener("input", () => rulesPreview());
  for (const eventName of ["keyup", "click", "select", "focus"]) {
    rulesInput.addEventListener(eventName, (event) => {
      if (eventName === "keyup" && ["Shift", "Control", "Meta", "Alt"].includes(event.key)) return;
      updateRulesSuggestion();
    });
  }
  rulesInput.addEventListener("blur", () => {
    $("#rules-ghost").hidden = true;
  });
  rulesInput.addEventListener("scroll", () => {
    $("#rules-ghost").scrollTop = rulesInput.scrollTop;
  });
  rulesInput.addEventListener("keydown", (event) => {
    if (event.isComposing) return;
    if (event.key === "Escape") {
      event.preventDefault();
      toggleRules(false);
      return;
    }
    if (handleAutoClose(event, rulesInput)) {
      event.preventDefault();
      return;
    }
    if (event.key === "Tab" && !event.ctrlKey && !event.metaKey && !event.altKey) {
      event.preventDefault();
      const assist = event.shiftKey ? null : computeAssist();
      if (assist) {
        acceptAssist(assist);
      } else if (event.shiftKey) {
        const { selectionStart: start, value } = rulesInput;
        const lineStart = value.lastIndexOf("\n", start - 1) + 1;
        if (value.startsWith("  ", lineStart)) replaceInRules(lineStart, lineStart + 2, "", Math.max(lineStart, start - 2));
      } else {
        const { selectionStart: start, selectionEnd: end } = rulesInput;
        replaceInRules(start, end, "  ");
      }
      return;
    }
    if (event.key === "Enter" && !event.shiftKey && !event.ctrlKey && !event.metaKey && !event.altKey) {
      event.preventDefault();
      handleRulesEnter(rulesInput);
    }
  });
  const box = $("#rules-suggestion");
  box.addEventListener("mousedown", (event) => event.preventDefault());
  box.addEventListener("click", (event) => {
    const button = event.target.closest("button.suggest");
    if (!button || !currentAssist) return;
    const assist = computeAssist() ?? currentAssist;
    acceptAssist(assist, Number(button.dataset.index));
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
    replaceInRules(0, rulesInput.value.length, wasm.default_template(), 0);
    rulesPreview();
  });
}

// ---------------------------------------------------------------------------
// Bindings
// ---------------------------------------------------------------------------

function bindControls() {
  $("#page-btn").addEventListener("click", cyclePage);
  $("#rules-btn").addEventListener("click", () => toggleRules());
  $("#print-btn").addEventListener("click", () => {
    flushNativeEdits();
    saveNow();
    window.print();
  });
  $("#template-select").addEventListener("change", async (event) => {
    const value = event.target.value;
    event.target.value = "";
    await swapTemplate(value);
  });
  for (const button of document.querySelectorAll("aside button")) {
    button.addEventListener("mousedown", (event) => event.preventDefault());
  }
  bindRules();
  bindSelectionBar();

  const root = sheetsRoot();
  root.addEventListener("beforeinput", handleBeforeInput);
  root.addEventListener("input", handleNativeInput);
  root.addEventListener("compositionstart", (event) => {
    if (closestCell(event.target)) return;
    const selection = getModelSelection();
    if (selection && !sameParagraph(selection)) replaceSelection(selection, "");
    composing = true;
  });
  root.addEventListener("compositionend", () => {
    composing = false;
    scheduleIdle();
  });
  root.addEventListener("copy", (event) => handleCopy(event, false));
  root.addEventListener("cut", (event) => handleCopy(event, true));
  root.addEventListener("dragstart", (event) => event.preventDefault());
  root.addEventListener("drop", (event) => event.preventDefault());
  root.addEventListener("focusout", (event) => {
    if (!closestCell(event.target)) flushNativeEdits();
  });
  document.addEventListener("paste", handlePaste);

  document.addEventListener("selectionchange", () => {
    scheduleSelectionBar();
    const selection = window.getSelection();
    if (!selection || !selection.rangeCount) return;
    if (closestCell(selection.anchorNode)) return;
    const element = closestPara(selection.focusNode);
    if (element && sheetsRoot().contains(element) && element.dataset.id !== activeParaId) {
      if (nativeEditId && nativeEditId !== element.dataset.id) {
        flushNativeEdits();
        nativeEditId = null;
      }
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
      if (!$("#selection-bar").hidden) {
        barSuppressedFor = selectionKey();
        hideSelectionBar();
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
    } else if (mod && !event.altKey && !inTextarea && ["b", "i", "u"].includes(event.key.toLowerCase())) {
      event.preventDefault();
      const key = event.key.toLowerCase();
      toggleMark(key === "b" ? "bold" : key === "i" ? "italic" : "underline");
    } else if (mod && event.key.toLowerCase() === "s") {
      event.preventDefault();
      flushNativeEdits();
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
    flushNativeEdits();
    hideSelectionBar();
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
