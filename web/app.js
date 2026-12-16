import init, * as wasm from "./pkg/angstrom_wasm.js";

const $ = (selector) => document.querySelector(selector);
const encoder = new TextEncoder();
const phoneLayout = window.matchMedia("screen and (max-width: 720px)");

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
  css += `--hang: ${hang};--template-font-size: ${style.resolved["font-size"] ?? "17px"};}\n`;
  if (style.resolved["text-align"] === "justify") {
    css += `@media screen and (max-width: 720px) { .sheet .${className} { text-align: left; } }\n`;
  }
  return css;
}

/** A table rule value (`0.75pt #333` or `none`) as a CSS border. */
function ruleBorder(value) {
  if (!value || value === "none") return "none";
  const [width, color = "currentcolor"] = value.split(/\s+/);
  return `${width} solid ${color}`;
}

/** CSS for every table, from the template's `Table` rule (with defaults). */
function tableCss(table) {
  if (!table) return "";
  const cell = ["font-family", "font-size", "line-height", "color", "font-variant-numeric"]
    .filter((key) => table[key])
    .map((key) => `${key}: ${table[key]};`)
    .join("");
  const fill = table["header-fill"] === "none" ? "transparent" : table["header-fill"];
  return `.report-table { width: ${table.width === "auto" ? "auto" : "100%"}; table-layout: ${table.width === "auto" ? "auto" : "fixed"}; border-top: ${ruleBorder(table["rule-top"])}; border-bottom: ${ruleBorder(table["rule-bottom"])}; }
.report-table td { padding: ${table["cell-padding-y"]} ${table["cell-padding-x"]}; border-bottom: ${ruleBorder(table["rule-rows"])}; }
.report-table .cell-edit { ${cell} --table-font-size: ${table["font-size"] ?? "var(--template-font-size)"}; }
.report-table tr.header-row td { background: ${fill}; font-weight: ${table["header-font-weight"]};${table["header-color"] ? ` color: ${table["header-color"]};` : ""} }
.report-table tr.header-row .cell-edit { font-weight: ${table["header-font-weight"]};${table["header-color"] ? ` color: ${table["header-color"]};` : ""} }
.report-table tr.header-last td { border-bottom: ${ruleBorder(table["rule-header"])}; }
.report-table tr:last-child td { border-bottom-color: ${(table["rule-rows"] === "none" ? "transparent" : table["rule-rows"]).split(/\s+/).pop()}; }
.report-table td.numeric { text-align: ${table["numeric-align"]}; }
`;
}

function generateTemplateCss(info, aliases = null) {
  let css = tableCss(info.table);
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
  const list = $("#styles");
  let active;
  for (const button of list.querySelectorAll("button")) {
    const on = button.dataset.role === role;
    button.setAttribute("aria-pressed", String(on));
    if (on) active = button;
  }
  if (active && phoneLayout.matches && list.clientWidth > 0) {
    const left = active.offsetLeft - list.scrollLeft;
    const right = left + active.offsetWidth;
    if (left < 0) list.scrollLeft += left - 2;
    else if (right > list.clientWidth) list.scrollLeft += right - list.clientWidth + 2;
  }
}

// When a paragraph's style changes, a ghost dot stays on the style it came
// from. Leaving the paragraph sends the dot to the new style, where it fades.
let styleTrail = null;
let styleDot = null;

function dotPlace(button) {
  return { x: button.offsetLeft + 4, y: button.offsetTop + button.offsetHeight / 2 - 3 };
}

function styleButton(role) {
  return $("#styles").querySelector(`button[data-role="${cssEscape(role)}"]`);
}

function placeStyleDot() {
  const trail = styleTrail;
  const button = trail && trail.role !== trail.origin ? styleButton(trail.origin) : null;
  if (!button) {
    styleDot?.remove();
    styleDot = null;
    return;
  }
  if (!styleDot) {
    styleDot = document.createElement("span");
    styleDot.className = "style-dot";
    styleDot.setAttribute("aria-hidden", "true");
  }
  if (styleDot.parentElement !== $("#styles")) $("#styles").appendChild(styleDot);
  const { x, y } = dotPlace(button);
  styleDot.style.left = `${x}px`;
  styleDot.style.top = `${y}px`;
}

function settleStyleTrail() {
  const trail = styleTrail;
  styleTrail = null;
  const dot = styleDot;
  styleDot = null;
  if (!dot) return;
  const target = trail ? styleButton(trail.role) : null;
  const still = window.matchMedia("(prefers-reduced-motion: reduce)").matches;
  if (!target || still) {
    dot.remove();
    return;
  }
  const to = dotPlace(target);
  const dx = to.x - parseFloat(dot.style.left);
  const dy = to.y - parseFloat(dot.style.top);
  dot.classList.add("travelling");
  const motion = dot.animate(
    [
      { transform: "translate(0, 0)", opacity: 1 },
      { transform: `translate(${dx}px, ${dy}px)`, opacity: 1, offset: 0.62 },
      { transform: `translate(${dx}px, ${dy}px) scale(1.6)`, opacity: 0 },
    ],
    { duration: 560, easing: "cubic-bezier(0.3, 0.7, 0.2, 1)" },
  );
  motion.onfinish = () => dot.remove();
}

function noteStyleChange(ids, role) {
  const sameIds =
    styleTrail && styleTrail.ids.length === ids.length && styleTrail.ids.every((id, i) => id === ids[i]);
  if (!sameIds) {
    if (styleTrail) settleStyleTrail();
    const origin = findTopParagraph(ids[0])?.role;
    styleTrail = { ids, origin, role };
  } else {
    styleTrail.role = role;
  }
}

function renderStyleButtons() {
  const container = $("#styles");
  const keep = [...container.querySelectorAll(".style-dot.travelling")];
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
    button.addEventListener("pointerdown", (event) => startStyleDrag(event, style.name, button));
    button.addEventListener("click", () => {
      if (suppressStyleClick) return;
      clearStylePreview();
      applyStyle(style.name);
    });
    container.appendChild(button);
  });
  for (const dot of keep) container.appendChild(dot);
  updateActiveStyle();
  placeStyleDot();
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

/**
 * The text range a paragraph element shows. A paragraph split across pages
 * is drawn as one element per sheet; `data-from` / `data-to` hold the text
 * offsets of its piece (no `data-to`: to the end).
 */
function fragmentRange(element, block) {
  const from = Math.min(block.text.length, Number(element.dataset.from ?? 0) || 0);
  const to = element.dataset.to === undefined ? block.text.length : Number(element.dataset.to);
  return { from, to: Math.max(from, Math.min(block.text.length, to)) };
}

/** The paragraph's marks inside `from..to`, shifted to the piece's start. */
function fragmentMarks(block, from, to) {
  return proseMarks(block)
    .map((mark) => ({
      kind: mark.kind,
      from: Math.max(from, mark.from) - from,
      to: Math.min(to, mark.to) - from,
    }))
    .filter((mark) => mark.to > mark.from);
}

function fillParagraph(element, block) {
  const { from, to } = fragmentRange(element, block);
  const text = block.text.slice(from, to);
  element.textContent = "";
  renderMarkedText(element, text, fragmentMarks(block, from, to));
  // An empty block needs a <br> so the caret can sit in it.
  if (!text) element.appendChild(document.createElement("br"));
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

function modelSignature(block, element = null) {
  const { from, to } = element ? fragmentRange(element, block) : { from: 0, to: block.text.length };
  const parts = [];
  for (const segment of markedSegments(block.text.slice(from, to), fragmentMarks(block, from, to))) {
    const key = ["bold", "italic", "underline"].filter((kind) => segment.kinds.includes(kind)).join("+");
    const last = parts[parts.length - 1];
    if (last && last.key === key) last.length += segment.text.length;
    else parts.push({ key, length: segment.text.length });
  }
  return parts.map((part) => `${part.key}:${part.length}`).join("|");
}

function buildParagraphElement(block, piece = null) {
  const element = document.createElement("div");
  element.className = `para role-${block.role}`;
  element.dataset.id = block.id;
  element.dataset.block = block.id;
  element.dataset.role = block.role;
  const from = piece?.from ?? 0;
  const to = piece?.to ?? null;
  if (from > 0) {
    element.dataset.from = String(from);
    element.classList.add("continued");
  }
  if (to !== null && to < block.text.length) {
    element.dataset.to = String(to);
    element.classList.add("split");
  }
  const marker = markers.get(block.id);
  if (marker && from === 0) element.dataset.marker = marker;
  fillParagraph(element, block);
  return element;
}

/** Rows at the top of a table that repeat on every page it continues onto. */
function headerRowCount(block) {
  return Math.min(block.rows.length, block.freeze?.rows ?? 1);
}

/**
 * The label above a table's continuation: its caption's number and the
 * template's `continued` text ("Table 3 (continued)"), styled like the
 * caption. `null` when the template turns the label off.
 */
function continuedLabel(block) {
  const text = activeTemplateInfo().table?.continued;
  if (!text || text === "none") return null;
  const label = text.replace(/^["']|["']$/g, "");
  const index = doc.blocks.findIndex((entry) => entry.id === block.id);
  const caption = doc.blocks[index - 1];
  const element = document.createElement("div");
  element.className = "table-continued";
  if (caption?.type === "paragraph") {
    element.classList.add("para", `role-${caption.role}`);
    const marker = markers.get(caption.id);
    const name = marker ? marker.replace(/[\s:.\u2014\u2013-]+$/u, "") : caption.text;
    element.textContent = `${name} ${label}`;
  } else {
    element.textContent = label;
  }
  return element;
}

/**
 * A table, or the rows `piece.from..piece.to` of one when it is split across
 * pages. A continuation repeats the header rows (read-only copies) under a
 * "(continued)" label.
 */
function buildTableElement(block, editable, piece = null) {
  const wrapper = document.createElement("div");
  wrapper.className = "table-block";
  wrapper.dataset.block = block.id;
  if (editable) wrapper.contentEditable = "false";
  const from = piece?.from ?? 0;
  const to = piece?.to ?? block.rows.length;
  if (from > 0) {
    wrapper.dataset.from = String(from);
    const label = continuedLabel(block);
    if (label) wrapper.appendChild(label);
  }
  if (to < block.rows.length) wrapper.dataset.to = String(to);
  const table = document.createElement("table");
  table.className = "report-table";
  table.dataset.id = block.id;
  table.style.setProperty("--table-columns", block.rows[0]?.length ?? 1);
  const headerRows = headerRowCount(block);
  // A column whose body cells are mostly numbers is a numeric column: its
  // header aligns with its figures (and takes the tabular style).
  const numericColumns = new Set();
  for (let column = 0; column < (block.rows[0]?.length ?? 0); column += 1) {
    let numbers = 0;
    let filled = 0;
    for (let row = headerRows; row < block.rows.length; row += 1) {
      const text = block.rows[row][column]?.paragraphs.map((p) => p.text).join(" ").trim() ?? "";
      if (!text) continue;
      filled += 1;
      if (/^[\s\-+−]?[\d.,%\s]+$/.test(text)) numbers += 1;
    }
    if (filled > 0 && numbers * 2 > filled) numericColumns.add(column);
  }
  const shown = [];
  if (from > 0) for (let index = 0; index < headerRows; index += 1) shown.push([index, true]);
  for (let index = from; index < to; index += 1) shown.push([index, false]);
  for (const [rowIndex, repeat] of shown) {
    const row = block.rows[rowIndex];
    const tr = document.createElement("tr");
    if (rowIndex < headerRows) tr.className = "header-row";
    if (rowIndex === headerRows - 1) tr.classList.add("header-last");
    if (repeat) tr.classList.add("repeat");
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
      if (rowIndex < headerRows && numericColumns.has(columnIndex)) td.classList.add("numeric");
      if (editable && !repeat) {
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
  }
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

function buildBlockElement(block, { editable, piece = null }) {
  if (block.type === "paragraph") return buildParagraphElement(block, piece);
  return buildTableElement(block, editable, piece);
}

/** Fewest lines on either side of a page break; matches the engine's WIDOW_LINES. */
const WIDOW_LINES = 2;

/**
 * Text offset where each of `lines` lines of a laid-out paragraph starts,
 * found by binary search on the top of each character's box.
 */
function lineStarts(element, lines, contentTop, lineHeight) {
  const nodes = [];
  let total = 0;
  const walker = document.createTreeWalker(element, NodeFilter.SHOW_TEXT);
  while (walker.nextNode()) {
    nodes.push({ node: walker.currentNode, at: total });
    total += walker.currentNode.nodeValue.length;
  }
  const range = document.createRange();
  const topOf = (offset) => {
    let low = 0;
    let high = nodes.length - 1;
    while (low < high) {
      const mid = (low + high + 1) >> 1;
      if (nodes[mid].at <= offset) low = mid;
      else high = mid - 1;
    }
    const { node, at } = nodes[low];
    const local = offset - at;
    range.setStart(node, local);
    range.setEnd(node, Math.min(node.nodeValue.length, local + 1));
    const rect = range.getClientRects()[0];
    return rect ? rect.top + rect.height / 2 : -Infinity;
  };
  const starts = [0];
  let from = 0;
  for (let k = 1; k < lines; k += 1) {
    const threshold = contentTop + k * lineHeight;
    let low = from + 1;
    let high = total;
    while (low < high) {
      const mid = (low + high) >> 1;
      if (topOf(mid) >= threshold) high = mid;
      else low = mid + 1;
    }
    // Never start a line between the halves of a surrogate pair.
    const code = element.textContent.charCodeAt(low - 1);
    if (code >= 0xd800 && code <= 0xdbff) low += 1;
    from = Math.min(total, low);
    starts.push(from);
  }
  starts.push(total);
  return starts;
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
    // Lines share the measured height so the pieces add up to the whole.
    const line = contentHeight / lines;
    // Only a paragraph with WIDOW_LINES on each side of a break can split.
    const splits = lines >= 2 * WIDOW_LINES && block.text.length > 0;
    measure = {
      before: paddingTop,
      space: paddingTop,
      after: paddingBottom,
      tail: 0,
      ends: Array.from({ length: lines + 1 }, (_, k) => k * line),
      starts: splits
        ? lineStarts(element, lines, rect.top + paddingTop, line)
        : Array.from({ length: lines + 1 }, (_, k) => (k === lines ? block.text.length : 0)),
      least: splits ? WIDOW_LINES : 1000,
      rest: splits ? WIDOW_LINES : 1000,
      breaks: null,
    };
  } else {
    measure = measureTable(block, element, bench, width);
  }
  bench.removeChild(element);
  const info = activeTemplateInfo();
  const names = new Set(info.styles.map((entry) => entry.name));
  let role = block.role;
  if (!names.has(role) && previewTemplate) {
    const moves = styleMoves(templateInfo, info);
    role = moves.get(role) ?? (names.has("Body") ? "Body" : info.styles[0]?.name);
  }
  // The engine keeps a paragraph as its role's rule says (`keep`).
  if (block.type === "paragraph") return { page: block.page ?? null, role, measure };
  return { page: block.page ?? null, measure };
}

/**
 * A table splits between rows. A page may not start inside the header rows
 * or before the first row under them, nor inside a merged cell; the rows
 * redrawn atop a continuation (header copies and the "(continued)" label)
 * are measured from a real continuation piece and reported as `head`.
 */
function measureTable(block, element, bench, width) {
  const sum = (list) => list.reduce((total, value) => total + value, 0);
  const heights = [...element.querySelectorAll("tr")].map((tr) => tr.getBoundingClientRect().height);
  const ends = [0];
  for (const height of heights) ends.push(ends[ends.length - 1] + height);
  const after = parseFloat(getComputedStyle(element.querySelector("table")).marginBottom) || 0;
  const total = element.getBoundingClientRect().height;
  const headerRows = headerRowCount(block);
  const breaks = ends.map((_, k) => k > headerRows && k < heights.length);
  block.rows.forEach((row, r) => {
    for (const cell of row) {
      for (let k = r + 1; cell && k < r + (cell.rowSpan || 1); k += 1) breaks[k] = false;
    }
  });
  let head = 0;
  const first = breaks.indexOf(true);
  if (first > 0) {
    const piece = buildTableElement(block, false, { from: first });
    piece.style.width = `${width}px`;
    bench.appendChild(piece);
    head = piece.getBoundingClientRect().height - after - sum(heights.slice(first));
    bench.removeChild(piece);
  }
  return {
    before: total - after - ends[ends.length - 1],
    space: 0,
    after,
    tail: 0,
    ends,
    starts: ends.map((_, index) => index),
    least: WIDOW_LINES,
    rest: WIDOW_LINES,
    breaks,
    head: Math.max(0, head),
  };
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
    .map((page) => `${page.block}.${page.offset}:${page.name ?? ""}`)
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
    const next = pages[index + 1] ?? { block: doc.blocks.length, offset: 0 };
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
    // Blocks from this page's start up to the next page's start; a block the
    // next page starts inside is drawn here only up to that offset.
    for (let blockIndex = startBlock; blockIndex < doc.blocks.length; blockIndex += 1) {
      const inside = blockIndex === next.block && next.offset > 0;
      if (blockIndex >= next.block && !inside && blockIndex > startBlock) break;
      const block = doc.blocks[blockIndex];
      const from = blockIndex === startBlock ? page.offset : 0;
      const to = inside ? next.offset : null;
      sheetElement.appendChild(buildBlockElement(block, { editable: true, piece: { from, to } }));
      if (inside) break;
    }
    // The folio is printed matter, not editable text: a page number in the
    // margin, from the Page rule's `folio` pattern and `folio-position`.
    if (sheet.folio) {
      const folio = document.createElement("div");
      folio.className = "folio";
      folio.dataset.position = sheet.folioPosition ?? "bottom-center";
      folio.setAttribute("aria-hidden", "true");
      folio.textContent = callWasm(() => wasm.folio(sheet.folio, index + 1, pages.length));
      sheetElement.appendChild(folio);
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
  // A justified paragraph's last line on a page is a full line, so justify it.
  for (const piece of sheetsElement.querySelectorAll(".para.split")) {
    if (getComputedStyle(piece).textAlign === "justify") piece.style.textAlignLast = "justify";
  }
  fitScale();
  if (pendingSelection) {
    const snapshot = pendingSelection;
    pendingSelection = null;
    restoreSelection(snapshot);
  }
  updatePageLabel();
  syncReportPreview();
}

/**
 * One scale for every sheet, taken from the standard page, so text with the
 * same formatting is the same size on every page. Sheets share a left edge;
 * a wider (landscape) sheet extends to the right and scrolls if it must.
 */
function fitScale() {
  const article = document.querySelector("article");
  const sheets = sheetsRoot();
  const styles = getComputedStyle(sheets);
  const padding = (parseFloat(styles.paddingLeft) || 0) + (parseFloat(styles.paddingRight) || 0);
  const main = $("#app");
  const tracks = getComputedStyle(main).display === "grid"
    ? getComputedStyle(main).gridTemplateColumns.split(" ").map(parseFloat)
    : [];
  const column = tracks.length >= 2 ? tracks[1] : article.clientWidth - padding;
  const base = parseFloat(getComputedStyle(document.documentElement).getPropertyValue("--paper-width")) || 794;
  const scale = Math.min(1, Math.max(220, column) / base);
  document.documentElement.style.setProperty("--sheet-scale", String(scale));
  for (const frame of document.querySelectorAll(".sheet-frame")) {
    const width = Number(frame.dataset.width);
    const height = Number(frame.dataset.height);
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

/** Every piece of paragraph `id`, in order (more than one when it is split across pages). */
function paraElements(id) {
  return [...sheetsRoot().querySelectorAll(`.para[data-id="${cssEscape(id)}"]`)];
}

/** Text offset where a paragraph piece starts. */
function pieceFrom(element) {
  return Number(element?.dataset.from ?? 0) || 0;
}

/** The piece of paragraph `id` that shows text offset `offset`. */
function pieceAt(id, offset) {
  let pick = null;
  for (const element of paraElements(id)) {
    if (!pick || pieceFrom(element) <= offset) pick = element;
  }
  return pick;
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
    return { id: para.dataset.id, offset: pieceFrom(para) + offsetAt(para, container, offset) };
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
  const start = (element) => pieceFrom(element);
  const end = (element) => pieceFrom(element) + element.textContent.length;
  if (forward && after) return { id: after.dataset.id, offset: start(after) };
  if (!forward && before) return { id: before.dataset.id, offset: end(before) };
  const element = after ?? before;
  return { id: element.dataset.id, offset: after ? start(after) : end(element) };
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

/**
 * Whether the browser may edit the selection itself: it lies inside one
 * paragraph piece. A paragraph split across pages is several elements, and
 * a native edit across them would merge the sheets' DOM.
 */
function nativeEditable(selection) {
  if (!sameParagraph(selection) || selection.tables.length) return false;
  const range = window.getSelection()?.rangeCount ? window.getSelection().getRangeAt(0) : null;
  return Boolean(range) && closestPara(range.startContainer) === closestPara(range.endContainer);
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
  const element = pieceAt(point.id, point.offset);
  if (!element) return null;
  return textPointIn(element, point.offset - pieceFrom(element));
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
    const element = pieceAt(focus.id, focus.offset);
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
  updateActiveTemplate();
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
  const pieces = paraElements(id);
  if (!block || !pieces.length) return false;
  const text = normalizeInlineText(pieces.map((piece) => piece.textContent).join(""));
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
    if (!block) continue;
    for (const element of paraElements(id)) {
      const structural = [...element.childNodes].some(
        (node) => node.nodeType === 1 && !TAG_KINDS[node.tagName] && node.tagName !== "BR",
      );
      const { from, to } = fragmentRange(element, block);
      if (structural || domSignature(element) !== modelSignature(block, element) ||
          (from === to && !element.querySelector("br"))) {
        fillParagraph(element, block);
        touched = true;
      }
    }
  }
  dirtyParagraphs.clear();
  const stray = [...sheetsRoot().querySelectorAll(".sheet")].some((sheet) =>
    [...sheet.childNodes].some(
      (node) =>
        !(
          node.nodeType === 1 &&
          (node.classList.contains("para") ||
            node.classList.contains("table-block") ||
            node.classList.contains("folio"))
        ),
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
    const data = normalizeInlineText(event.data ?? "");
    if (pendingMarks && selection.collapsed && samePoint(pendingMarks.point, selection.from) && data) {
      event.preventDefault();
      insertWithPending(selection.from, data);
      return;
    }
    if ([...data].length === 1 && pairInProse(selection, data)) {
      event.preventDefault();
      return;
    }
    if (nativeEditable(selection)) return native();
    event.preventDefault();
    replaceSelection(selection, event.data ?? event.dataTransfer?.getData("text/plain") ?? "");
  } else if (type === "insertCompositionText") {
    native();
  } else if (BACKWARD_DELETES.has(type) || FORWARD_DELETES.has(type) || type === "deleteContent") {
    if (!selection.collapsed || selection.tables.length) {
      if (nativeEditable(selection)) return native();
      event.preventDefault();
      replaceSelection(selection, "");
      return;
    }
    if (type === "deleteContentBackward" && selection.from.offset > 0 && erasePairInProse(selection)) {
      event.preventDefault();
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
    } else if (atPieceEdge(selection.from, BACKWARD_DELETES.has(type))) {
      // Deleting across a page break inside a paragraph: one character, by the engine.
      event.preventDefault();
      const text = block.text;
      const back = BACKWARD_DELETES.has(type);
      let from = back ? selection.from.offset - 1 : selection.from.offset;
      let to = back ? selection.from.offset : selection.from.offset + 1;
      if (back && from > 0 && isHighSurrogate(text.charCodeAt(from - 1))) from -= 1;
      if (!back && isHighSurrogate(text.charCodeAt(from))) to += 1;
      replaceSelection({ ...selection, from: { id: block.id, offset: from }, to: { id: block.id, offset: to }, collapsed: false }, "");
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

/** Whether `point` sits at the start (`backward`) or end of its paragraph piece, inside the paragraph. */
function atPieceEdge(point, backward) {
  const pieces = paraElements(point.id);
  if (pieces.length < 2) return false;
  return pieces.some((piece, index) => {
    const from = pieceFrom(piece);
    return backward
      ? index > 0 && point.offset === from
      : index < pieces.length - 1 && point.offset === pieceFrom(pieces[index + 1]);
  });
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
  if (rulesOpen || closestCell(event.target)) return;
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
  if (rulesOpen || event.target?.matches("textarea, input")) return;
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
  if (styleDrag || suppressStyleClick) return;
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

/** Alt+Up / Alt+Down: step the paragraph through the template's styles. */
function stepStyle(delta) {
  const id = selectedTopParagraphIds()[0] ?? activeParaId;
  const block = id ? findTopParagraph(id) : null;
  if (!block) return;
  const names = templateInfo.styles.map((style) => style.name);
  const index = Math.max(0, names.indexOf(block.role));
  applyStyle(names[(index + delta + names.length) % names.length]);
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
    noteStyleChange(ids, role);
    applyResult(json, { selection: selectionSnapshot() });
  } catch (err) {
    showError(String(err));
  }
}

/** First block of the sheet holding the caret (or the active block). */
function currentSheetStart() {
  const selection = window.getSelection();
  const node = selection?.rangeCount ? selection.getRangeAt(0).startContainer : null;
  const element = node && (node.nodeType === 1 ? node : node.parentElement);
  let sheet = element?.closest?.(".sheet");
  if (!sheet || !sheetsRoot().contains(sheet)) {
    const id = activeBlockId ?? activeParaId;
    sheet = id ? sheetsRoot().querySelector(`[data-block="${cssEscape(id)}"]`)?.closest(".sheet") : null;
  }
  return sheet?.firstElementChild?.dataset.block ?? doc.blocks[0]?.id;
}

function currentPageName() {
  return findBlock(currentSheetStart())?.page ?? null;
}

function updatePageLabel() {
  const label = $("#page-kind");
  if (label) label.textContent = currentPageName() ?? "Standard";
}

/** Change the kind of page from the current page to the end; earlier pages keep theirs. */
function cyclePage() {
  flushNativeEdits();
  const firstId = currentSheetStart();
  const lastId = doc.blocks[doc.blocks.length - 1]?.id;
  const block = findBlock(firstId);
  if (!block || !lastId) return;
  const names = [null, ...templateInfo.page.named.map((entry) => entry.name)];
  const current = block.page ?? null;
  const next = names[(names.indexOf(current) + 1) % names.length];
  try {
    const json = callWasm(() =>
      wasm.set_page(JSON.stringify(doc), firstId, lastId, next === null ? undefined : next),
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

// Formatting chosen at a blank caret applies to the next text typed there.
let pendingMarks = null;
const MARK_KINDS = ["bold", "italic", "underline"];

function samePoint(a, b) {
  return Boolean(a && b && a.id === b.id && a.offset === b.offset);
}

/** Mark kinds the next typed character would carry (marks extend at their end). */
function marksAtCaret(point) {
  const kinds = new Set();
  for (const mark of doc.marks) {
    if (comparePoints(mark.from, point) < 0 && comparePoints(mark.to, point) >= 0) kinds.add(mark.kind);
  }
  return kinds;
}

function caretKinds(point) {
  if (pendingMarks && samePoint(pendingMarks.point, point)) return pendingMarks.kinds;
  return marksAtCaret(point);
}

function togglePendingMark(kind, point) {
  const base = marksAtCaret(point);
  const kinds = new Set(caretKinds(point));
  if (kinds.has(kind)) kinds.delete(kind);
  else kinds.add(kind);
  const same = kinds.size === base.size && [...kinds].every((k) => base.has(k));
  pendingMarks = same ? null : { point, kinds };
  scheduleSelectionBar();
}

/** Make `from..to` (one paragraph) carry exactly `kinds`. */
function markRangeAs(json, from, to, kinds) {
  for (const kind of MARK_KINDS) {
    const next = JSON.parse(json);
    const covered = next.marks.some(
      (mark) =>
        mark.kind === kind &&
        coversInDoc(next, mark, from, to),
    );
    if (covered !== kinds.has(kind)) {
      json = callWasm(() => wasm.toggle_mark(json, from.id, from.offset, to.id, to.offset, kind));
    }
  }
  return json;
}

function coversInDoc(docObject, mark, from, to) {
  const order = new Map();
  let ordinal = 0;
  for (const block of docObject.blocks) {
    if (block.type === "paragraph") order.set(block.id, ordinal++);
    else for (const row of block.rows) for (const cell of row) if (cell) for (const p of cell.paragraphs) order.set(p.id, ordinal++);
  }
  const cmp = (a, b) => (order.get(a.id) ?? 0) - (order.get(b.id) ?? 0) || a.offset - b.offset;
  return cmp(mark.from, from) <= 0 && cmp(mark.to, to) >= 0;
}

function insertWithPending(point, text) {
  flushNativeEdits();
  const kinds = pendingMarks.kinds;
  pendingMarks = null;
  try {
    let json = callWasm(() =>
      wasm.replace_range(JSON.stringify(doc), point.id, point.offset, point.id, point.offset, text),
    );
    const end = { id: point.id, offset: point.offset + text.length };
    json = markRangeAs(json, point, end, kinds);
    applyResult(json, { selection: { anchor: end, focus: end } });
  } catch (err) {
    showError(String(err));
  }
}

function toggleMark(kind) {
  flushNativeEdits();
  const prose = getModelSelection();
  if (prose && prose.collapsed && !prose.tables.length) {
    togglePendingMark(kind, prose.from);
    return;
  }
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
  if (rulesOpen || pointerSelecting || (phoneLayout.matches && !$("#template-menu").hidden)) {
    return hideSelectionBar();
  }
  const viewportTop = phoneLayout.matches ? window.visualViewport?.offsetTop ?? 0 : 0;
  const viewportBottom = phoneLayout.matches
    ? Math.min($("#editor-tools").getBoundingClientRect().top, viewportTop + (window.visualViewport?.height ?? window.innerHeight))
    : window.innerHeight;
  const range = markRange();
  // At a blank caret the bar shows only while formatting waits for the next text.
  const caret = !range && pendingMarks ? getModelSelection() : null;
  const waiting = caret && caret.collapsed && samePoint(caret.from, pendingMarks.point);
  if (!range && !waiting) {
    barSuppressedFor = null;
    return hideSelectionBar();
  }
  if (barSuppressedFor && barSuppressedFor === selectionKey()) return hideSelectionBar();
  barSuppressedFor = null;
  const domRange = window.getSelection().getRangeAt(0);
  const rects = [...domRange.getClientRects()].filter(
    (rect) => (waiting ? rect.height > 0 : rect.width > 0) && rect.bottom > viewportTop && rect.top < viewportBottom,
  );
  if (!rects.length && waiting) {
    const box = paraElement(pendingMarks.point.id)?.getBoundingClientRect();
    if (box) rects.push(box);
  }
  if (!rects.length) return hideSelectionBar();
  const left = Math.min(...rects.map((rect) => rect.left));
  const right = Math.max(...rects.map((rect) => rect.right));
  const top = Math.min(...rects.map((rect) => rect.top));
  const bottom = Math.max(...rects.map((rect) => rect.bottom));
  for (const button of bar.querySelectorAll("[data-mark]")) {
    const on = waiting
      ? pendingMarks.kinds.has(button.dataset.mark)
      : isMarkActive(button.dataset.mark, range);
    button.setAttribute("aria-pressed", String(on));
  }
  bar.hidden = false;
  const width = bar.offsetWidth;
  const height = bar.offsetHeight;
  const coarse = window.matchMedia("(pointer: coarse)").matches;
  let y = coarse ? bottom + 12 : top - height - 8;
  if (phoneLayout.matches) {
    const above = top - height - 8;
    const below = bottom + 12;
    if (y < viewportTop + 8 || y + height > viewportBottom - 8) {
      if (above >= viewportTop + 8) y = above;
      else if (below + height <= viewportBottom - 8) y = below;
      else return hideSelectionBar();
    }
  } else {
    if (y < 8) y = Math.min(bottom + 8, window.innerHeight - height - 8);
    if (y + height > window.innerHeight - 8) y = Math.max(8, top - height - 8);
  }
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
// ---------------------------------------------------------------------------
// Typesetting panel
//
// A transparent textarea takes the keys and the caret; a view behind it shows
// the same text with its parts told apart by weight, slant and tone, problems
// underlined with their message beside the line, and what Tab would add as a
// ghost at the caret. The engine (rules_press / rules_complete / rules_check)
// decides what every key means; this code only connects it to the screen.
// ---------------------------------------------------------------------------

function ruleOffset(source, role) {
  const escaped = role.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");
  const match = new RegExp(`(?:^|\\})\\s*${escaped}\\s*\\{`).exec(source);
  if (!match) return 0;
  return match.index + match[0].indexOf(role);
}

let rulesLook = null;
let rulesLookText = null;
let rulesOffer = null;
let rulesFocused = false;
let rulesFrame = null;

function rulesInput() {
  return $("#rules-input");
}

function lookAtRules() {
  const text = rulesInput().value;
  if (rulesLookText !== text) {
    try {
      rulesLook = JSON.parse(callWasm(() => wasm.rules_check(text)));
    } catch (err) {
      rulesLook = { problems: [], tokens: [], names: [] };
      showError(String(err));
    }
    rulesLookText = text;
  }
  return rulesLook;
}

/** Problems wait until the caret leaves them; a link problem waits for a name being typed. */
function shownProblems(look, head) {
  if (!rulesFocused) return look.problems;
  const naming = look.names.some(([from, to]) => head >= from && head <= to);
  return look.problems.filter(
    (problem) => !(head >= problem.from && head <= problem.to) && !(problem.link && naming),
  );
}

function computeOffer() {
  const input = rulesInput();
  if (!rulesFocused || input.selectionStart !== input.selectionEnd) return null;
  try {
    return JSON.parse(callWasm(() => wasm.rules_complete(input.value, input.selectionStart)));
  } catch {
    return null;
  }
}

function scheduleRulesView() {
  if (rulesFrame !== null) return;
  rulesFrame = requestAnimationFrame(() => {
    rulesFrame = null;
    renderRulesView();
  });
}

function renderRulesView() {
  if (!rulesOpen) return;
  const input = rulesInput();
  const view = $("#rules-view");
  const text = input.value;
  const look = lookAtRules();
  const head = input.selectionEnd;
  const problems = shownProblems(look, head);
  rulesOffer = computeOffer();

  // Per-character look: token kind and whether it is wrong.
  const kinds = new Array(text.length).fill("");
  for (const [from, to, kind] of look.tokens) {
    for (let i = from; i < to; i += 1) kinds[i] = kind;
  }
  const bad = new Uint8Array(text.length);
  for (const { from, to } of problems) for (let i = from; i < to; i += 1) bad[i] = 1;
  // Widgets: the ghost at the caret, one message at the end of each line.
  const widgets = new Map();
  const addWidget = (at, html) => widgets.set(at, (widgets.get(at) ?? "") + html);
  if (rulesOffer) {
    const ghost = rulesOffer.ghost.replace(/\n/g, " ");
    addWidget(head, `<span class="rule-ghost${rulesOffer.swap ? " swap" : ""}">${escapeHtml(ghost)}</span>`);
  }
  const lines = new Set();
  for (const { to, message } of problems) {
    const end = text.indexOf("\n", to) < 0 ? text.length : text.indexOf("\n", to);
    if (lines.has(end)) continue;
    lines.add(end);
    addWidget(end, `<span class="rule-anchor"><span class="rule-message">${escapeHtml(message)}</span></span>`);
  }

  let html = "";
  let run = "";
  let runKey = null;
  const flush = () => {
    if (!run) return;
    const [kind, wrong] = runKey.split("|");
    const classes = [kind && `rule-${kind}`, wrong === "1" && "rule-bad"].filter(Boolean).join(" ");
    html += classes ? `<span class="${classes}">${escapeHtml(run)}</span>` : escapeHtml(run);
    run = "";
  };
  for (let i = 0; i <= text.length; i += 1) {
    if (widgets.has(i)) {
      flush();
      html += widgets.get(i);
    }
    if (i === text.length) break;
    const key = `${kinds[i]}|${bad[i]}`;
    if (key !== runKey) {
      flush();
      runKey = key;
    }
    run += text[i];
  }
  flush();
  view.innerHTML = `${html}\n​`;
  const scrollbar = input.offsetWidth - input.clientWidth;
  view.style.paddingRight = `${12 + scrollbar}px`;
  view.scrollTop = input.scrollTop;
  reportRules(look, problems);
}

/** The one quiet line under the box: what Tab would add, and a problem out of sight. */
function reportRules(look, problems) {
  const hint = $("#rules-hint");
  hint.replaceChildren();
  const offer = rulesOffer;
  if (offer) {
    const kbd = document.createElement("kbd");
    kbd.textContent = "Tab";
    hint.appendChild(kbd);
    offer.options.slice(0, 6).forEach((option, index) => {
      const swappable =
        index === 0 || (offer.insert.includes(offer.options[0]) && !option.startsWith("new "));
      const element = document.createElement(swappable ? "button" : "span");
      element.textContent = option;
      if (index === 0) element.className = "first";
      if (swappable) {
        element.type = "button";
        element.dataset.index = String(index);
      }
      hint.appendChild(element);
    });
  }
  const box = $("#rules-diagnostics");
  const view = $("#rules-view");
  const [first] = problems;
  let message = "";
  if (first) {
    const line = rulesInput().value.slice(0, first.to).split("\n").length;
    const anchor = view.querySelector(".rule-anchor");
    const top = anchor ? anchor.offsetTop - view.scrollTop : -1;
    const inSight = anchor && top >= 0 && top < view.clientHeight - 8;
    if (phoneLayout.matches || !inSight || !rulesFocused) message = `Line ${line}. ${first.message}`;
  }
  if (box.textContent !== message) box.textContent = message;
  const ready = look.problems.length === 0;
  $("#rules-apply").disabled = !ready;
}

function rulesSelect(anchor, head = anchor) {
  const input = rulesInput();
  const start = Math.min(anchor, head);
  const end = Math.max(anchor, head);
  input.setSelectionRange(start, end, head < anchor ? "backward" : "forward");
}

/** Replace `from..to`, keeping the text field's own undo. */
function replaceInRules(from, to, insert, anchor = from + insert.length, head = anchor) {
  const input = rulesInput();
  input.focus({ preventScroll: true });
  if (from !== to || insert) {
    input.setSelectionRange(from, to);
    let done = false;
    try {
      done = document.execCommand("insertText", false, insert);
    } catch {}
    if (!done) {
      input.setRangeText(insert, from, to, "end");
      input.dispatchEvent(new Event("input"));
    }
  }
  rulesSelect(anchor, head);
  keepCaretInView();
  scheduleRulesView();
}

function keepCaretInView() {
  const input = rulesInput();
  const lineHeight = parseFloat(getComputedStyle(input).lineHeight) || 19;
  const lines = input.value.slice(0, input.selectionEnd).split("\n").length;
  const y = lines * lineHeight;
  if (y > input.scrollTop + input.clientHeight - 40) input.scrollTop = y - input.clientHeight + 48;
  else if (y - lineHeight < input.scrollTop) input.scrollTop = Math.max(0, y - lineHeight - 8);
}

function runRulesEdit(edit) {
  if (!edit) return false;
  replaceInRules(edit.from, edit.to, edit.insert, edit.anchor, edit.head);
  return true;
}

function pressRules(key) {
  const input = rulesInput();
  let edit = null;
  try {
    edit = JSON.parse(
      callWasm(() => wasm.rules_press(input.value, input.selectionStart, input.selectionEnd, key)),
    );
  } catch {}
  return runRulesEdit(edit);
}

function takeOffer(index = 0) {
  // Always from the text as it is now: a fast key may have landed since the view.
  const offer = computeOffer();
  if (!offer) return false;
  if (index === 0) return runRulesEdit(offer);
  const option = offer.options[index];
  const insert = offer.insert.replace(offer.options[0], option);
  const anchor = offer.from + insert.length + (offer.anchor - offer.from - offer.insert.length);
  return runRulesEdit({ from: offer.from, to: offer.to, insert, anchor, head: anchor });
}

/** Tab takes the offer, or moves to the next value to fill in. */
function rulesTab() {
  if (takeOffer()) return true;
  const input = rulesInput();
  try {
    const next = JSON.parse(callWasm(() => wasm.rules_next_value(input.value, input.selectionStart)));
    if (next) {
      rulesSelect(next[0], next[1]);
      keepCaretInView();
      scheduleRulesView();
      return true;
    }
  } catch {}
  return false;
}

let lastPreviewSource = null;
function rulesPreview() {
  const text = rulesInput().value;
  const look = lookAtRules();
  scheduleRulesView();
  if (look.problems.length) return false;
  const source = callWasm(() => wasm.rules_tidy(text));
  if (source === lastPreviewSource) return true;
  try {
    const info = JSON.parse(callWasm(() => wasm.parse_template(source)));
    previewTemplate = { source, info };
    lastPreviewSource = source;
    applyPreviewCss(source, info);
    render();
    fillPlayground();
    return true;
  } catch (err) {
    $("#rules-diagnostics").textContent = String(err);
    $("#rules-apply").disabled = true;
    return false;
  }
}

function applyRules() {
  const input = rulesInput();
  const look = lookAtRules();
  const [first] = look.problems;
  if (first) {
    rulesFocused = false;
    rulesSelect(first.from, first.to);
    keepCaretInView();
    scheduleRulesView();
    return;
  }
  const source = callWasm(() => wasm.rules_tidy(input.value));
  try {
    const json = callWasm(() => wasm.apply_template(JSON.stringify(doc), source));
    previewTemplate = null;
    applyResult(json);
    toggleRules(false);
  } catch (err) {
    showError(String(err));
  }
}

function toggleRules(force) {
  const open = force ?? !rulesOpen;
  if (open === rulesOpen) return;
  flushNativeEdits();
  if (open) {
    toggleTemplateMenu(false);
    if (phoneLayout.matches) phoneReportScroll = window.scrollY;
  }
  rulesOpen = open;
  $("#rules-panel").hidden = !rulesOpen;
  $("#app").classList.toggle("editing", rulesOpen);
  $("#rules-btn").setAttribute("aria-expanded", String(rulesOpen));
  hideSelectionBar();
  if (rulesOpen) {
    syncReportPreview();
    clearStylePreview();
    const input = rulesInput();
    input.value = doc.template;
    previewTemplate = null;
    lastPreviewSource = null;
    rulesLookText = null;
    $("#phone-library-result").textContent = "";
    setPhoneView("rules");
    if (phoneLayout.matches) {
      document.activeElement?.blur();
      $("#phone-workspace-back").focus({ preventScroll: true });
    } else {
      input.focus({ preventScroll: true });
      rulesFocused = true;
    }
    const role = activeParaRole() ?? "Body";
    const offset = ruleOffset(input.value, role);
    input.setSelectionRange(offset, offset);
    const lines = input.value.slice(0, offset).split("\n").length - 1;
    const lineHeight = parseFloat(getComputedStyle(input).lineHeight) || 19;
    input.scrollTop = Math.max(0, lines * lineHeight - 60);
    rulesPreview();
    renderRulesView();
  } else {
    closeBuilder({ focus: false });
    syncReportPreview();
    previewTemplate = null;
    $("#rules-hint").replaceChildren();
    $("#rules-diagnostics").textContent = "";
    refreshTemplate();
    if (!phoneLayout.matches && activeParaId) {
      const block = findTopParagraph(activeParaId);
      if (block) setCaret({ id: activeParaId, offset: block.text.length });
    }
    render();
    if (phoneLayout.matches) {
      window.scrollTo({ top: phoneReportScroll });
      const returnTo = $("#app").classList.contains("phone-tools-open") ? "#rules-btn" : "#phone-drawer-toggle";
      $(returnTo).focus({ preventScroll: true });
    }
  }
  requestAnimationFrame(fitScale);
}

function bindRules() {
  const input = rulesInput();
  input.addEventListener("input", () => rulesPreview());
  input.addEventListener("focus", () => {
    rulesFocused = true;
    scheduleRulesView();
  });
  input.addEventListener("blur", () => {
    rulesFocused = false;
    scheduleRulesView();
  });
  input.addEventListener("scroll", () => {
    $("#rules-view").scrollTop = input.scrollTop;
    scheduleRulesView();
  });
  document.addEventListener("selectionchange", () => {
    if (rulesOpen && document.activeElement === input) scheduleRulesView();
  });
  input.addEventListener("beforeinput", (event) => {
    if (event.isComposing || event.inputType !== "insertText") return;
    const data = event.data ?? "";
    if ([...data].length !== 1) return;
    if (pressRules(data)) event.preventDefault();
  });
  input.addEventListener("keydown", (event) => {
    if (event.isComposing) return;
    const mod = event.ctrlKey || event.metaKey;
    if (event.key === "Escape") {
      event.preventDefault();
      event.stopPropagation();
      if (phoneLayout.matches) phoneWorkspaceBack();
      else if (building) closeBuilder();
      else toggleRules(false);
    } else if (event.key === "Enter" && mod) {
      event.preventDefault();
      applyRules();
    } else if (event.key === "Enter" && !event.altKey) {
      event.preventDefault();
      pressRules("Enter");
    } else if (event.key === "Backspace" && !mod && !event.altKey) {
      if (pressRules("Backspace")) event.preventDefault();
    } else if (event.key === "Tab" && !event.shiftKey && !mod && !event.altKey) {
      if (rulesTab()) event.preventDefault();
    }
  });
  const hint = $("#rules-hint");
  hint.addEventListener("mousedown", (event) => event.preventDefault());
  hint.addEventListener("click", (event) => {
    const button = event.target.closest("button[data-index]");
    if (button) takeOffer(Number(button.dataset.index));
  });
  new ResizeObserver(() => scheduleRulesView()).observe(input);
  $("#rules-apply").addEventListener("click", applyRules);
  $("#rules-cancel").addEventListener("click", () => toggleRules(false));
  $("#rules-defaults").addEventListener("click", () => {
    replaceInRules(0, input.value.length, wasm.default_template(), 0);
    rulesPreview();
  });
}

// ---------------------------------------------------------------------------
// Brackets and quotes in the report: they close themselves, a typed closer
// steps over the one waiting, and Backspace removes an empty pair.
// ---------------------------------------------------------------------------

const PROSE_PAIRS = { "(": ")", "[": "]", "{": "}", '"': '"', "“": "”", "‘": "’", "'": "'" };
const PROSE_CLOSERS = new Set(Object.values(PROSE_PAIRS));
const WORDISH = /[\p{L}\p{N}]/u;

function proseReplace(json, id, from, to, text) {
  return callWasm(() => wasm.replace_range(json, id, from, id, to, text));
}

/** Handle a typed character as a pair, wrap, or step-over; true when handled. */
function pairInProse(selection, ch) {
  if (!sameParagraph(selection) || selection.tables.length) return false;
  const block = findTopParagraph(selection.from.id);
  if (!block) return false;
  flushNativeEdits();
  const { id } = block;
  const text = findTopParagraph(id).text;
  const at = selection.from.offset;
  const end = selection.to.offset;
  const closer = PROSE_PAIRS[ch];
  const next = text[at] ?? "";
  const prev = text[at - 1] ?? "";
  try {
    if (at !== end) {
      if (!closer) return false;
      let json = proseReplace(JSON.stringify(doc), id, end, end, closer);
      json = proseReplace(json, id, at, at, ch);
      applyResult(json, {
        selection: { anchor: { id, offset: at + 1 }, focus: { id, offset: end + 1 } },
      });
      return true;
    }
    if (PROSE_CLOSERS.has(ch) && next === ch) {
      restoreSelection({ anchor: { id, offset: at + 1 }, focus: { id, offset: at + 1 } }, { scroll: false });
      return true;
    }
    if (!closer) return false;
    if (next && WORDISH.test(next)) return false;
    // A quote right after a letter is an apostrophe or a closing quote.
    if (closer === ch && prev && WORDISH.test(prev)) return false;
    if ((ch === "'" || ch === "‘") && prev && WORDISH.test(prev)) return false;
    const json = proseReplace(JSON.stringify(doc), id, at, at, ch + closer);
    const caretPoint = { id, offset: at + 1 };
    applyResult(json, { selection: { anchor: caretPoint, focus: caretPoint } });
    return true;
  } catch (err) {
    showError(String(err));
    return true;
  }
}

/** Backspace between an empty pair removes both; true when handled. */
function erasePairInProse(selection) {
  if (!selection.collapsed) return false;
  const block = findTopParagraph(selection.from.id);
  if (!block) return false;
  const at = selection.from.offset;
  const prev = block.text[at - 1];
  if (!prev || PROSE_PAIRS[prev] === undefined || PROSE_PAIRS[prev] !== block.text[at]) return false;
  flushNativeEdits();
  try {
    const json = proseReplace(JSON.stringify(doc), block.id, at - 1, at + 1, "");
    const caretPoint = { id: block.id, offset: at - 1 };
    applyResult(json, { selection: { anchor: caretPoint, focus: caretPoint } });
  } catch (err) {
    showError(String(err));
  }
  return true;
}

// ---------------------------------------------------------------------------
// Drag styles in the sidebar to reorder the template's rules
// ---------------------------------------------------------------------------

let styleDrag = null;
let suppressStyleClick = false;

function styleButtons() {
  return [...$("#styles").querySelectorAll("button[data-role]")];
}

function stylesAreRow() {
  return getComputedStyle($("#styles")).display === "flex" &&
    getComputedStyle($("#styles")).flexDirection.startsWith("row");
}

function startStyleDrag(event, name, button) {
  if (event.button !== 0 || rulesOpen) return;
  styleDrag = {
    name,
    button,
    x: event.clientX,
    y: event.clientY,
    touch: event.pointerType !== "mouse",
    active: false,
    target: null,
    timer: null,
  };
  if (styleDrag.touch) {
    styleDrag.timer = setTimeout(() => activateStyleDrag(), 320);
  }
}

function activateStyleDrag() {
  if (!styleDrag || styleDrag.active) return;
  styleDrag.active = true;
  clearStylePreview();
  styleDrag.button.classList.add("dragging");
  $("#styles").classList.add("sorting");
  navigator.vibrate?.(8);
}

function moveStyleDrag(event) {
  const drag = styleDrag;
  if (!drag) return;
  const dx = event.clientX - drag.x;
  const dy = event.clientY - drag.y;
  if (!drag.active) {
    if (drag.touch) {
      if (Math.hypot(dx, dy) > 8) endStyleDrag(false);
      return;
    }
    if (Math.hypot(dx, dy) < 5) return;
    activateStyleDrag();
  }
  event.preventDefault();
  const row = stylesAreRow();
  drag.button.style.transform = row ? `translateX(${dx}px)` : `translateY(${dy}px)`;
  const buttons = styleButtons().filter((b) => b !== drag.button);
  let target = null;
  for (const button of buttons) {
    const rect = button.getBoundingClientRect();
    const middle = row ? rect.left + rect.width / 2 : rect.top + rect.height / 2;
    if ((row ? event.clientX : event.clientY) < middle) {
      target = button;
      break;
    }
  }
  drag.target = target;
  for (const button of buttons) {
    button.classList.toggle("drop-before", button === target);
    button.classList.toggle("drop-after", !target && button === buttons[buttons.length - 1]);
  }
}

function endStyleDrag(commit) {
  const drag = styleDrag;
  styleDrag = null;
  if (!drag) return;
  clearTimeout(drag.timer);
  $("#styles").classList.remove("sorting");
  for (const button of styleButtons()) {
    button.classList.remove("dragging", "drop-before", "drop-after");
    button.style.transform = "";
  }
  if (!drag.active) return;
  clearStylePreview();
  suppressStyleClick = true;
  setTimeout(() => {
    suppressStyleClick = false;
  }, 0);
  if (!commit) return;
  const before = drag.target?.dataset.role ?? "";
  const names = templateInfo.styles.map((style) => style.name);
  const from = names.indexOf(drag.name);
  const to = before ? names.indexOf(before) : names.length;
  if (to === from || to === from + 1) return;
  try {
    const moved = JSON.parse(callWasm(() => wasm.rules_move(doc.template, drag.name, before)));
    if (!moved) return;
    const json = callWasm(() => wasm.apply_template(JSON.stringify(doc), moved));
    applyResult(json, { selection: selectionSnapshot() });
  } catch (err) {
    showError(String(err));
  }
}

function bindStyleDrag() {
  window.addEventListener("pointermove", moveStyleDrag, { passive: false });
  window.addEventListener("pointerup", () => endStyleDrag(true));
  window.addEventListener("pointercancel", () => endStyleDrag(false));
  $("#styles").addEventListener(
    "touchmove",
    (event) => {
      if (styleDrag?.active) event.preventDefault();
    },
    { passive: false },
  );
  $("#styles").addEventListener("contextmenu", (event) => {
    if (styleDrag) event.preventDefault();
  });
}

// ---------------------------------------------------------------------------
// Template builder: a playground page that shows every declared style in its
// own look, beside a library of other templates to borrow rules from.
// ---------------------------------------------------------------------------

let building = false;
let libraryTemplate = null;
const SAVED_TEMPLATES_KEY = "angstrom.templates.v1";
const BUILT_IN_TEMPLATES = [
  { id: "default", label: "Default" },
  { id: "proposal", label: "Proposal" },
  { id: "engineering-report", label: "Engineering Report" },
  { id: "essay", label: "Essay" },
  { id: "notes", label: "Notes" },
];

function savedTemplates() {
  try {
    const list = JSON.parse(localStorage.getItem(SAVED_TEMPLATES_KEY) || "[]");
    return Array.isArray(list) ? list.filter((t) => t && t.name && t.source) : [];
  } catch {
    return [];
  }
}

function previewSource() {
  return previewTemplate ? previewTemplate.source : doc.template;
}

/** Keep one paragraph per declared style; text the writer typed stays. */
function fillPlayground() {
  if (!building) return;
  const sheet = $("#playground-sheet");
  const info = activeTemplateInfo();
  const names = info.styles.map((style) => style.name);
  for (const element of [...sheet.children]) {
    if (!element.classList.contains("para") || !names.includes(element.dataset.role)) element.remove();
  }
  names.forEach((name, index) => {
    if (sheet.querySelector(`.para[data-role="${cssEscape(name)}"]`)) return;
    const element = document.createElement("div");
    element.className = `para role-${name}`;
    element.dataset.role = name;
    element.textContent = name;
    const later = names
      .slice(index + 1)
      .map((other) => sheet.querySelector(`.para[data-role="${cssEscape(other)}"]`))
      .find(Boolean);
    sheet.insertBefore(element, later ?? null);
  });
  for (const element of sheet.children) {
    element.className = `para role-${element.dataset.role}`;
  }
  const paras = [...sheet.children];
  requestAnimationFrame(sizePlayground);
  try {
    const synthetic = {
      version: 2,
      template: previewSource(),
      blocks: paras.map((element, index) => ({
        type: "paragraph",
        id: `g${index + 1}`,
        role: element.dataset.role,
        text: "",
      })),
      marks: [],
    };
    const numbered = JSON.parse(callWasm(() => wasm.numbers(JSON.stringify(synthetic))));
    const byId = new Map(numbered.map((entry) => [entry.id, entry.marker]));
    paras.forEach((element, index) => {
      const marker = byId.get(`g${index + 1}`);
      if (marker) element.dataset.marker = marker;
      else delete element.dataset.marker;
    });
  } catch {}
}

function libraryStatus(message) {
  const status = $("#library-status");
  status.textContent = message;
  clearTimeout(libraryStatus.timer);
  libraryStatus.timer = setTimeout(() => {
    status.textContent = "";
  }, 2200);
}

function renderLibrary() {
  const list = $("#library-list");
  list.replaceChildren();
  $("#library-back").hidden = !libraryTemplate;
  $("#library-title").textContent = libraryTemplate ? libraryTemplate.label : "Templates";
  updatePhoneBackLabel();
  if (!libraryTemplate) {
    const entries = [
      ...BUILT_IN_TEMPLATES.map((t) => ({ ...t, kind: "starter" })),
      ...savedTemplates().map((t) => ({ id: `saved:${t.name}`, label: t.name, kind: "saved", source: t.source })),
    ];
    for (const entry of entries) {
      const button = document.createElement("button");
      button.type = "button";
      button.className = "library-item";
      button.innerHTML = `<span>${escapeHtml(entry.label)}</span><small>${entry.kind}</small>`;
      button.addEventListener("click", () => openLibraryTemplate(entry));
      list.appendChild(button);
    }
    return;
  }
  let info = null;
  try {
    info = JSON.parse(callWasm(() => wasm.parse_template(libraryTemplate.source)));
  } catch {}
  // The formats look exactly as they would in a report, numbering included.
  let css = "";
  for (const style of info?.styles ?? []) css += styleRuleCss(`lib-role-${style.name}`, style);
  $("#library-css").textContent = css;
  const styles = libraryTemplate.blocks.filter((block) => !block.page);
  let numbered = new Map();
  try {
    const synthetic = {
      version: 2,
      template: libraryTemplate.source,
      blocks: styles.map((block, index) => ({ type: "paragraph", id: `l${index + 1}`, role: block.name, text: "" })),
      marks: [],
    };
    numbered = new Map(
      JSON.parse(callWasm(() => wasm.numbers(JSON.stringify(synthetic)))).map((entry) => [entry.id, entry.marker]),
    );
  } catch {}
  for (const block of libraryTemplate.blocks) {
    const button = document.createElement("button");
    button.type = "button";
    button.className = `library-item format${block.page ? " page" : ""}`;
    button.title = block.text;
    const label = document.createElement(block.page ? "span" : "div");
    label.textContent = block.name;
    if (!block.page) {
      label.className = `para lib-role-${block.name}`;
      const marker = numbered.get(`l${styles.indexOf(block) + 1}`);
      if (marker) label.dataset.marker = marker;
    }
    button.appendChild(label);
    button.addEventListener("click", () => copyRuleIn(block, button));
    list.appendChild(button);
  }
}

async function openLibraryTemplate(entry) {
  let source = entry.source;
  try {
    if (!source) source = entry.id === "default" ? wasm.default_template() : await fetchTemplate(entry.id);
  } catch (err) {
    showError(String(err));
    return;
  }
  if (!building) return;
  const blocks = JSON.parse(callWasm(() => wasm.rules_blocks(source)));
  libraryTemplate = { label: entry.label, source, blocks };
  renderLibrary();
  if (phoneLayout.matches) window.scrollTo({ top: 0 });
  $("#library-list button")?.focus({ preventScroll: true });
}

function libraryBack() {
  libraryTemplate = null;
  renderLibrary();
  if (phoneLayout.matches) window.scrollTo({ top: 0 });
  $("#library-list button")?.focus({ preventScroll: true });
}

/** Copy one rule into the template being edited; a rule of that name is replaced. */
function copyRuleIn(original, button) {
  // Reveal the textarea before editing so native undo still records the copy.
  if (phoneLayout.matches) setPhoneView("rules");
  const input = rulesInput();
  const current = input.value;
  const mine = JSON.parse(callWasm(() => wasm.rules_blocks(current)));
  const existing = mine.find((rule) => rule.name === original.name);
  // A `next` that names a style this template lacks is dropped.
  const names = new Set([...mine.filter((rule) => !rule.page).map((rule) => rule.name), original.name]);
  const text = original.text
    .split("\n")
    .filter((line) => {
      const match = /^\s*next:\s*([^;]+);?\s*$/.exec(line);
      return !match || names.has(match[1].trim());
    })
    .join("\n");
  const block = { ...original, text };
  if (existing) {
    replaceInRules(existing.from, existing.to, block.text, existing.from);
    libraryStatus(`Replaced ${block.name}`);
  } else {
    const gap = current.endsWith("\n") ? "" : "\n";
    const at = current.length;
    replaceInRules(at, at, `${gap}${block.text}\n`, at + gap.length);
    libraryStatus(`Added ${block.name}`);
  }
  rulesPreview();
  if (phoneLayout.matches) {
    const status = $("#phone-library-result");
    status.textContent = existing ? `Replaced ${block.name} from the library.` : `Added ${block.name} from the library.`;
    $("#phone-workspace-nav button[data-phone-view='rules']").focus({ preventScroll: true });
  } else button.focus({ preventScroll: true });
}

function saveLibraryTemplate(event) {
  event.preventDefault();
  const field = $("#library-name");
  const name = field.value.trim();
  if (!name) return;
  const source = callWasm(() => wasm.rules_tidy(rulesInput().value));
  const list = savedTemplates().filter((t) => t.name !== name);
  list.push({ name, source });
  try {
    localStorage.setItem(SAVED_TEMPLATES_KEY, JSON.stringify(list));
    libraryStatus(`Saved ${name}`);
  } catch {
    showError("Could not save the template in this browser.");
  }
  field.value = "";
  if (!libraryTemplate) renderLibrary();
}

function openBuilder() {
  if (!rulesOpen) toggleRules(true);
  building = true;
  libraryTemplate = null;
  $("#app").classList.add("building");
  $("#builder-btn").setAttribute("aria-pressed", "true");
  sheetsRoot().hidden = true;
  $("#playground").hidden = false;
  $("#library").hidden = false;
  buildGuide();
  fillPlayground();
  renderLibrary();
  setPhoneView("sample", { focus: true });
  sizePlayground();
  window.scrollTo({ top: 0 });
}

function closeBuilder({ focus = true } = {}) {
  if (!building) return;
  building = false;
  $("#app").classList.remove("building");
  $("#builder-btn").setAttribute("aria-pressed", "false");
  sheetsRoot().hidden = false;
  $("#playground").hidden = true;
  $("#library").hidden = true;
  requestAnimationFrame(fitScale);
  if (focus && rulesOpen) {
    if (phoneLayout.matches) setPhoneView("rules", { focus: true });
    else rulesInput().focus({ preventScroll: true });
  }
}

function bindBuilder() {
  $("#builder-btn").addEventListener("click", () => (building ? closeBuilder() : openBuilder()));
  $("#library-back").addEventListener("click", libraryBack);
  $("#library-save").addEventListener("submit", saveLibraryTemplate);
  $("#library").addEventListener("keydown", (event) => {
    if (event.key !== "Escape") return;
    event.preventDefault();
    event.stopPropagation();
    if (libraryTemplate) libraryBack();
    else closeBuilder();
  });
  // Clicking a style in the playground shows its rule in the editor.
  $("#playground-sheet").addEventListener("click", (event) => {
    const role = event.target.closest?.(".para")?.dataset.role;
    if (!role) return;
    const input = rulesInput();
    const offset = ruleOffset(input.value, role);
    input.setSelectionRange(offset, offset);
    const lineHeight = parseFloat(getComputedStyle(input).lineHeight) || 19;
    const lines = input.value.slice(0, offset).split("\n").length - 1;
    input.scrollTop = Math.max(0, lines * lineHeight - 40);
    scheduleRulesView();
  });
}

// ---------------------------------------------------------------------------
// Template menu (right panel): a button that opens the list of templates and
// names the active one when the report's template matches a known template.
// ---------------------------------------------------------------------------

const knownTemplates = new Map();

async function loadKnownTemplates() {
  for (const entry of BUILT_IN_TEMPLATES) {
    try {
      const source = entry.id === "default" ? wasm.default_template() : await fetchTemplate(entry.id);
      knownTemplates.set(entry.id, { label: entry.label, source, tidy: wasm.rules_tidy(source) });
    } catch {}
  }
  updateActiveTemplate();
}

function templateEntries() {
  const entries = BUILT_IN_TEMPLATES.filter((entry) => knownTemplates.has(entry.id)).map((entry) => ({
    id: entry.id,
    ...knownTemplates.get(entry.id),
  }));
  for (const saved of savedTemplates()) {
    entries.push({ id: `saved:${saved.name}`, label: saved.name, source: saved.source, tidy: null, saved: true });
  }
  return entries;
}

function activeTemplateEntry() {
  let mine;
  try {
    mine = wasm.rules_tidy(doc.template);
  } catch {
    return null;
  }
  return (
    templateEntries().find((entry) => (entry.tidy ?? wasm.rules_tidy(entry.source)) === mine) ?? null
  );
}

function updateActiveTemplate() {
  const label = $("#template-active");
  if (!label || !doc) return;
  const active = activeTemplateEntry();
  label.textContent = active ? active.label : "";
  label.hidden = !active;
  if (!$("#template-menu").hidden) renderTemplateMenu();
}

function renderTemplateMenu() {
  const menu = $("#template-menu");
  const active = activeTemplateEntry();
  menu.replaceChildren();
  for (const entry of templateEntries()) {
    const item = document.createElement("button");
    item.type = "button";
    item.setAttribute("role", "menuitemradio");
    item.setAttribute("aria-checked", String(active?.id === entry.id));
    item.innerHTML = `<span>${escapeHtml(entry.label)}</span>${entry.saved ? "<small>saved</small>" : ""}`;
    // The menu stays open so templates can be tried one after another.
    item.addEventListener("click", async () => {
      await swapTemplateSource(entry.source);
      renderTemplateMenu();
      if (!menu.hidden) menu.querySelector('[aria-checked="true"]')?.focus({ preventScroll: true });
    });
    menu.appendChild(item);
  }
}

function toggleTemplateMenu(force) {
  const menu = $("#template-menu");
  const open = force ?? menu.hidden;
  if (open) renderTemplateMenu();
  menu.hidden = !open;
  $("#template-btn").setAttribute("aria-expanded", String(open));
  $("#phone-templates").setAttribute("aria-expanded", String(open));
  $("#phone-template-header").hidden = !open;
  $("#app").classList.toggle("phone-templates-open", open);
  scheduleSelectionBar();
  if (open) {
    const target = menu.querySelector('[aria-checked="true"]') ?? menu.querySelector("button");
    target?.focus({ preventScroll: true });
  }
}

async function swapTemplateSource(source) {
  flushNativeEdits();
  try {
    const json = callWasm(() => wasm.apply_template(JSON.stringify(doc), source));
    applyResult(json);
  } catch (err) {
    showError(String(err));
  }
}

function bindTemplatePanel() {
  $("#template-btn").addEventListener("mousedown", (event) => event.preventDefault());
  $("#template-btn").addEventListener("click", () => toggleTemplateMenu());
  $("#template-menu").addEventListener("mousedown", (event) => event.preventDefault());
  $("#template-menu").addEventListener("keydown", (event) => {
    const items = [...$("#template-menu").querySelectorAll("button")];
    const index = items.indexOf(document.activeElement);
    if (event.key === "Escape") {
      event.preventDefault();
      event.stopPropagation();
      toggleTemplateMenu(false);
      $(phoneLayout.matches ? "#phone-templates" : "#template-btn").focus({ preventScroll: true });
    } else if (event.key === "ArrowDown" || event.key === "ArrowUp") {
      event.preventDefault();
      const step = event.key === "ArrowDown" ? 1 : -1;
      items[(index + step + items.length) % items.length]?.focus({ preventScroll: true });
    }
  });
  document.addEventListener("pointerdown", (event) => {
    if ($("#template-menu").hidden) return;
    if (!event.target.closest("#template-panel, #phone-templates")) toggleTemplateMenu(false);
  });
  loadKnownTemplates();
}

// ---------------------------------------------------------------------------
// Playground pages: a portrait page of styles and a guide page.
// ---------------------------------------------------------------------------

const GUIDE_HTML = `
<h1>Playing with typesetting</h1>
<p>Each rule in the box on the left names a paragraph style and says how it looks. Edit a rule and the page beside it changes as you type. Copy any example below into the box, then press <b>Enter</b> to tidy it.</p>
<h2>Page</h2>
<p><code>Page</code> sets the paper for every page. A named page such as <code>Page Landscape</code> is a second kind of page that a passage or table can ask for (Page in the left rail). A numbered page such as <code>Page 1</code> applies to one printed page only.</p>
<pre>Page {
  size: A4;
  orientation: portrait;
}
Page Landscape {
  orientation: landscape;
}</pre>
<p>Sizes: A3, A4, A5, Letter, Legal. Orientation: portrait or landscape.</p>
<p>A <code>folio</code> prints a page number in the margin: write the pattern in quotes, with <code>1</code> for the page number and a second <code>1</code> for the page count. <code>folio-position</code> puts it in one of the four corners or centres. A numbered page such as <code>Page 1</code> can turn it off, for a cover.</p>
<pre>Page {
  folio: "Page 1 of 1";
  folio-position: bottom-center;
}
Page 1 {
  folio: none;
}</pre>
<h2>Body, and every other style</h2>
<p><code>Body</code> must exist. Every other style starts from Body and only states what differs, so changing Body's font changes the whole report.</p>
<pre>Body {
  font-family: "Source Serif 4", serif;
  font-size: 11pt;
  line-height: 1.45;
}
Shout {
  font-weight: 600;
  text-transform: uppercase;
  next: Body;
}</pre>
<h2>Settings</h2>
<dl>
<dt>font-family</dt><dd>Typefaces to try, in order. Quote names with spaces.<pre>font-family: "Source Sans 3", sans-serif;</pre></dd>
<dt>font-size</dt><dd>In points; a bare number means points.<pre>font-size: 14pt;</pre></dd>
<dt>font-weight</dt><dd>400 regular or 600 semibold.<pre>font-weight: 600;</pre></dd>
<dt>font-style</dt><dd>italic or normal.<pre>font-style: italic;</pre></dd>
<dt>font-variant-numeric</dt><dd>How figures are drawn: <code>lining-nums</code> (full height) or <code>oldstyle-nums</code> (with descenders, for prose), and <code>tabular-nums</code> (equal width, for columns) or <code>proportional-nums</code>.<pre>font-variant-numeric: oldstyle-nums proportional-nums;
font-variant-numeric: lining-nums tabular-nums;</pre></dd>
<dt>line-height</dt><dd>Space per line as a multiple of the size, no unit.<pre>line-height: 1.5;</pre></dd>
<dt>letter-spacing</dt><dd>Extra space between letters, in em. Good for capitals.<pre>letter-spacing: 0.08em;</pre></dd>
<dt>word-spacing</dt><dd>Extra space between words, in points.<pre>word-spacing: 1pt;</pre></dd>
<dt>color</dt><dd>A hex value or a colour name.<pre>color: #1d6b72;</pre></dd>
<dt>text-align</dt><dd>left, center, right or justify.<pre>text-align: justify;</pre></dd>
<dt>text-indent</dt><dd>First-line indent in points; negative hangs the first line, for bullets and numbers.<pre>text-indent: -11pt;</pre></dd>
<dt>text-transform</dt><dd>uppercase, capitalize, lowercase or none.<pre>text-transform: uppercase;</pre></dd>
<dt>text-decoration</dt><dd>underline, line-through or none.<pre>text-decoration: underline;</pre></dd>
<dt>padding-top · padding-bottom</dt><dd>Space above and below the paragraph, in points.<pre>padding-top: 18pt;
padding-bottom: 6pt;</pre></dd>
<dt>padding-left · padding-right</dt><dd>Inset from the margins, in points.<pre>padding-left: 18pt;
padding-right: 18pt;</pre></dd>
<dt>next</dt><dd>The style a new paragraph takes when you press Enter at the end of this one.<pre>next: Body;</pre></dd>
<dt>marker</dt><dd>Numbering written as the first number, in quotes. Each 1 counts; a style whose marker extends another's (1.1. under 1.) restarts with it.<pre>marker: "1.";
marker: "1.1.";
marker: "Table 1:";
marker: "•";</pre></dd>
<dt>keep</dt><dd>What stays together across a page break. <b>next</b> keeps this paragraph on the page where the next one starts (headings, table captions); <b>previous</b> keeps it with the end of the one before (figure captions); <b>together</b> never splits it; <b>none</b> lets it go. Combine words with spaces. Unset, headings keep <code>next together</code>, table captions <code>next</code> and figure captions <code>previous</code>. Every paragraph leaves at least two lines on each side of a break.<pre>keep: next together;
keep: previous;
keep: none;</pre></dd>
</dl>
<h2>Table</h2>
<p>One <code>Table</code> rule styles every table: its rules, header, padding, numbers and the label on a table that continues onto the next page. Header rows are the first <code>freeze.rows</code> rows of the table and repeat on each page it continues onto. Unset settings keep the booktabs defaults.</p>
<pre>Table {
  font-family: "Source Sans 3", sans-serif;
  font-size: 9.5pt;
  font-variant-numeric: lining-nums tabular-nums;
  rule-top: 1pt #1a1d21;
  rule-header: 0.5pt #1a1d21;
  rule-bottom: 1pt #1a1d21;
  rule-rows: 0.25pt #d1d5db;
  numeric-align: right;
  width: full;
  continued: "(continued)";
}</pre>
<p>Rules are <code>none</code> or a width and a colour. <code>header-fill</code>, <code>header-color</code>, <code>header-font-weight</code>, <code>cell-padding-x</code>, <code>cell-padding-y</code> and <code>width: auto</code> are also available; <code>continued: none</code> turns the label off.</p>
<h2>Try a new style</h2>
<pre>Aside {
  font-family: "Source Sans 3", sans-serif;
  font-size: 10pt;
  color: #55656b;
  padding-left: 24pt;
  marker: "Note 1:";
  next: Body;
}</pre>
`;

function buildGuide() {
  const guide = $("#guide-sheet");
  if (guide.childElementCount) return;
  guide.innerHTML = GUIDE_HTML;
  for (const pre of guide.querySelectorAll("pre")) {
    const button = document.createElement("button");
    button.type = "button";
    button.className = "guide-copy";
    button.textContent = "Copy";
    button.addEventListener("click", async () => {
      try {
        await navigator.clipboard.writeText(pre.firstChild.textContent);
        button.textContent = "Copied";
      } catch {
        const range = document.createRange();
        range.selectNodeContents(pre.firstChild);
        getSelection().removeAllRanges();
        getSelection().addRange(range);
        button.textContent = "Select ⌘C";
      }
      setTimeout(() => {
        button.textContent = "Copy";
      }, 1400);
    });
    const code = document.createElement("span");
    code.textContent = pre.textContent;
    pre.replaceChildren(code, button);
  }
}

/** Give the playground pages the standard portrait page size. */
function sizePlayground() {
  if (!building) return;
  let sheet;
  try {
    sheet = JSON.parse(callWasm(() => wasm.sheet_metrics(previewSource(), 0, null)));
  } catch {
    return;
  }
  const width = Math.min(sheet.width, sheet.height);
  const height = Math.max(sheet.width, sheet.height);
  for (const frame of document.querySelectorAll(".playground-frame")) {
    const page = frame.querySelector(".sheet");
    page.style.width = `${width}px`;
    page.style.padding = `${sheet.margin}px`;
    page.style.height = "auto";
    page.style.minHeight = `${height}px`;
    frame.dataset.width = width;
    frame.dataset.height = Math.max(height, page.scrollHeight);
    page.style.height = `${frame.dataset.height}px`;
  }
  fitScale();
}

// ---------------------------------------------------------------------------
// Continuous arrow movement between pages
// ---------------------------------------------------------------------------

function caretRect() {
  const selection = window.getSelection();
  if (!selection.rangeCount) return null;
  const range = document.createRange();
  range.setStart(selection.focusNode, selection.focusOffset);
  range.collapse(true);
  const rect = [...range.getClientRects()].find((r) => r.height > 0) ?? range.getBoundingClientRect();
  if (rect.height > 0) return rect;
  const para = closestPara(selection.focusNode);
  return para ? para.getBoundingClientRect() : null;
}

function lineRectAt(para, offset) {
  const point = textPointIn(para, offset);
  const range = document.createRange();
  range.setStart(point.node, point.offset);
  range.collapse(true);
  const rect = [...range.getClientRects()].find((r) => r.height > 0);
  return rect ?? para.getBoundingClientRect();
}

let arrowGoalX = null;

/**
 * ArrowUp on a sheet's first line or ArrowDown on its last line moves to the
 * nearest line of the neighbouring sheet at the same horizontal position,
 * instead of letting the browser guess across the gap between pages.
 */
function crossPageArrow(event) {
  if (event.altKey || event.ctrlKey || event.metaKey) return false;
  const down = event.key === "ArrowDown";
  const selection = window.getSelection();
  if (!selection.rangeCount || closestCell(selection.focusNode)) return false;
  const para = closestPara(selection.focusNode);
  if (!para || !sheetsRoot().contains(para)) return false;
  const sheet = para.closest(".sheet");
  const blocks = [...sheet.children].filter((child) =>
    child.matches(".para, .table-block"),
  );
  const edge = down ? blocks[blocks.length - 1] : blocks[0];
  if (edge !== para) return false;
  const here = caretRect();
  if (!here) return false;
  const text = para.textContent.length;
  const boundary = lineRectAt(para, down ? text : 0);
  const onEdgeLine = down ? here.top >= boundary.top - 2 : here.top <= boundary.top + 2;
  if (!onEdgeLine) return false;
  const frames = [...sheetsRoot().querySelectorAll(".sheet")];
  const neighbour = frames[frames.indexOf(sheet) + (down ? 1 : -1)];
  if (!neighbour) return false;
  const paras = [...neighbour.querySelectorAll(":scope > .para")];
  const target = down ? paras[0] : paras[paras.length - 1];
  if (!target) return false;
  event.preventDefault();
  const x = arrowGoalX ?? here.left;
  target.scrollIntoView({ block: "nearest" });
  const line = lineRectAt(target, down ? 0 : target.textContent.length);
  const y = line.top + line.height / 2;
  const box = target.getBoundingClientRect();
  const clampedX = Math.max(box.left + 1, Math.min(box.right - 1, x));
  let node = null;
  let offset = 0;
  const hit = document.caretRangeFromPoint?.(clampedX, y);
  if (hit && target.contains(hit.startContainer)) {
    node = hit.startContainer;
    offset = hit.startOffset;
  } else {
    const point = textPointIn(target, down ? 0 : target.textContent.length);
    node = point.node;
    offset = point.offset;
  }
  if (event.shiftKey) selection.extend(node, offset);
  else selection.setBaseAndExtent(node, offset, node, offset);
  arrowGoalX = x;
  return true;
}

// ---------------------------------------------------------------------------
// Bindings
// ---------------------------------------------------------------------------

// Phone-only navigation shares the report, rules input and template actions
// with desktop. Changing views never reinitializes the draft.
let phoneReportScroll = 0;
const phoneViewHelp = {
  rules: "Edit paragraph and page rules. Apply to keep your changes.",
  preview: "Read the report with your draft rules. Nothing is applied yet.",
  sample: "Try your styles on sample text. Edits here don’t change the report.",
  guide: "See what each rule does and copy an example to try.",
  library: "Browse templates, copy individual rules, or save your draft as a template.",
};

function syncReportPreview() {
  const root = sheetsRoot();
  const readOnly = rulesOpen && phoneLayout.matches;
  root.inert = rulesOpen && !readOnly;
  if (root.contentEditable !== String(!readOnly)) root.contentEditable = String(!readOnly);
  if (readOnly) root.setAttribute("aria-readonly", "true");
  else root.removeAttribute("aria-readonly");
  const editable = String(!readOnly);
  for (const cell of root.querySelectorAll(`.cell-edit[contenteditable="${!readOnly ? "false" : "true"}"]`)) {
    cell.contentEditable = editable;
  }
}

function setPhoneDrawer(open, { focus = false } = {}) {
  const toggle = $("#phone-drawer-toggle");
  $("#app").classList.toggle("phone-tools-open", open);
  toggle.setAttribute("aria-expanded", String(open));
  toggle.setAttribute("aria-label", open ? "Collapse tools" : "More tools");
  if (focus) toggle.focus({ preventScroll: true });
  scheduleSelectionBar();
}

function setPhoneView(view, { focus = false } = {}) {
  $("#app").dataset.phoneView = view;
  $("#phone-workspace-title").textContent = building ? "Template builder" : "Typesetting";
  $("#phone-workspace-help").textContent = phoneViewHelp[view];
  updatePhoneBackLabel();
  for (const button of $("#phone-workspace-nav").querySelectorAll("[data-phone-view]")) {
    const active = button.dataset.phoneView === view;
    button.setAttribute("aria-pressed", String(active));
    if (active && focus && phoneLayout.matches) button.focus({ preventScroll: true });
  }
  if (phoneLayout.matches) window.scrollTo({ top: 0 });
  if (view === "rules") scheduleRulesView();
}

function phoneLibraryDetailOpen() {
  return building && $("#app").dataset.phoneView === "library" && Boolean(libraryTemplate);
}

function updatePhoneBackLabel() {
  const label = phoneLibraryDetailOpen() ? "Back to template library"
    : building ? "Back to typesetting" : "Back to editor tools";
  $("#phone-workspace-back").setAttribute("aria-label", label);
}

function phoneWorkspaceBack() {
  if (phoneLibraryDetailOpen()) libraryBack();
  else if (building) closeBuilder();
  else toggleRules(false);
}

function bindPhoneLayout() {
  const drawer = $("#phone-drawer-toggle");
  drawer.addEventListener("mousedown", (event) => event.preventDefault());
  drawer.addEventListener("click", () => setPhoneDrawer(drawer.getAttribute("aria-expanded") !== "true"));
  $("#phone-templates").addEventListener("click", () => toggleTemplateMenu(true));
  $("#phone-template-back").addEventListener("click", () => {
    toggleTemplateMenu(false);
    $("#phone-templates").focus({ preventScroll: true });
  });
  $("#phone-workspace-back").addEventListener("click", phoneWorkspaceBack);
  $("#phone-workspace-nav").addEventListener("click", (event) => {
    const button = event.target.closest("button[data-phone-view]");
    if (button) setPhoneView(button.dataset.phoneView, { focus: true });
  });
  const syncViewport = () => {
    const viewport = window.visualViewport;
    const editingField = document.activeElement?.matches("input, textarea, [contenteditable='true']");
    const inset = phoneLayout.matches && editingField && viewport?.scale === 1
      ? Math.max(0, window.innerHeight - viewport.height - viewport.offsetTop)
      : 0;
    const keyboard = inset > 90;
    document.documentElement.classList.toggle("phone-keyboard-open", keyboard);
    document.documentElement.style.setProperty("--phone-keyboard", `${keyboard ? inset : 0}px`);
    scheduleSelectionBar();
  };
  window.visualViewport?.addEventListener("resize", syncViewport);
  window.visualViewport?.addEventListener("scroll", syncViewport);
  document.addEventListener("focusin", syncViewport);
  document.addEventListener("focusout", () => requestAnimationFrame(syncViewport));
  phoneLayout.addEventListener("change", () => {
    syncViewport();
    syncReportPreview();
    updateActiveStyle();
  });
}

// Phone share popover: the server exposes the LAN URL and a QR SVG; the button
// stays hidden when there is no LAN address (or no server at all).
function bindShare() {
  const wrap = $("#share");
  const button = $("#share-btn");
  const pop = $("#share-pop");
  const close = () => {
    pop.hidden = true;
    button.setAttribute("aria-expanded", "false");
  };
  button.addEventListener("click", (event) => {
    event.stopPropagation();
    if (pop.hidden) {
      pop.hidden = false;
      button.setAttribute("aria-expanded", "true");
    } else {
      close();
    }
  });
  document.addEventListener("click", (event) => {
    if (!pop.hidden && !wrap.contains(event.target)) close();
  });
  document.addEventListener("keydown", (event) => {
    if (event.key === "Escape" && !pop.hidden) {
      close();
      button.focus();
    }
  });
  fetch("/api/network")
    .then((response) => (response.ok ? response.json() : null))
    .then((info) => {
      if (!info?.url || !info?.qr) return;
      $("#share-qr").innerHTML = info.qr;
      $("#share-url").textContent = info.url;
      button.hidden = false;
    })
    .catch(() => {});
}

async function downloadDocx() {
  const button = $("#docx-btn");
  const status = $("#docx-status");
  const notes = $("#docx-notes");
  button.disabled = true;
  status.textContent = "Preparing DOCX…";
  notes.hidden = true;
  notes.open = false;
  try {
    flushNativeEdits();
    const snapshot = JSON.stringify(doc);
    const fonts = await Promise.all([
      "SourceSerif4-Regular.ttf", "SourceSerif4-It.ttf",
      "SourceSerif4-Semibold.ttf", "SourceSerif4-SemiboldIt.ttf",
      "SourceSans3-Regular.ttf", "SourceSans3-Semibold.ttf",
    ].map(async (file) => {
      const response = await fetch(`/fonts/${file}`);
      if (!response.ok) throw new Error(`Could not load ${file}`);
      return new Uint8Array(await response.arrayBuffer());
    }));
    const result = wasm.export_docx(snapshot, ...fonts);
    const warnings = JSON.parse(result.warnings_json());
    const blob = new Blob([result.into_bytes()], {
      type: "application/vnd.openxmlformats-officedocument.wordprocessingml.document",
    });
    const url = URL.createObjectURL(blob);
    const link = document.createElement("a");
    link.href = url;
    link.download = "report.docx";
    document.body.append(link);
    link.click();
    link.remove();
    setTimeout(() => URL.revokeObjectURL(url), 1000);
    notes.querySelector("ul").replaceChildren(...warnings.map((warning) => {
      const item = document.createElement("li");
      item.textContent = warning;
      return item;
    }));
    notes.hidden = warnings.length === 0;
    status.textContent = warnings.length ? "DOCX ready with layout notes." : "DOCX ready.";
  } catch (err) {
    status.textContent = `DOCX export failed: ${err.message ?? String(err)}`;
  } finally {
    button.disabled = false;
  }
}

function bindControls() {
  $("#page-btn").addEventListener("click", cyclePage);
  $("#rules-btn").addEventListener("click", () => toggleRules());
  $("#print-btn").addEventListener("click", () => {
    flushNativeEdits();
    saveNow();
    window.print();
  });
  $("#docx-btn").addEventListener("click", downloadDocx);
  for (const button of document.querySelectorAll("aside button")) {
    button.addEventListener("mousedown", (event) => event.preventDefault());
  }
  bindRules();
  bindSelectionBar();
  bindStyleDrag();
  bindBuilder();
  bindTemplatePanel();
  bindPhoneLayout();

  const root = sheetsRoot();
  root.addEventListener("beforeinput", handleBeforeInput);
  root.addEventListener("input", handleNativeInput);
  let compositionPoint = null;
  root.addEventListener("compositionstart", (event) => {
    if (closestCell(event.target)) return;
    const selection = getModelSelection();
    compositionPoint = selection?.collapsed ? selection.from : null;
    if (selection && !sameParagraph(selection)) replaceSelection(selection, "");
    composing = true;
  });
  root.addEventListener("compositionend", () => {
    composing = false;
    const waiting = pendingMarks && samePoint(pendingMarks.point, compositionPoint);
    if (waiting) {
      flushNativeEdits();
      const kinds = pendingMarks.kinds;
      const end = getModelSelection()?.from;
      pendingMarks = null;
      if (end && end.id === compositionPoint.id && end.offset > compositionPoint.offset) {
        try {
          const json = markRangeAs(JSON.stringify(doc), compositionPoint, end, kinds);
          applyResult(json, { history: false, selection: { anchor: end, focus: end } });
        } catch (err) {
          showError(String(err));
        }
      }
    }
    scheduleIdle();
  });
  root.addEventListener("keydown", (event) => {
    if (event.key === "ArrowDown" || event.key === "ArrowUp") {
      if (crossPageArrow(event)) return;
    } else if (event.key !== "Shift") {
      arrowGoalX = null;
    }
  });
  root.addEventListener("pointerdown", () => {
    arrowGoalX = null;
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
    if (pendingMarks) {
      const caret = getModelSelection();
      if (!caret || !caret.collapsed || !samePoint(caret.from, pendingMarks.point)) pendingMarks = null;
    }
    if (styleTrail && !rulesOpen) {
      const focus = closestPara(window.getSelection()?.focusNode);
      if (focus && sheetsRoot().contains(focus) && !styleTrail.ids.includes(focus.dataset.id)) {
        settleStyleTrail();
      }
    }
    updatePageLabel();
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

  const peek = (on) => $("#app").classList.toggle("peek", on);
  window.addEventListener("keyup", (event) => {
    if (event.key === "Alt") peek(false);
  });
  window.addEventListener("blur", () => peek(false));
  document.addEventListener("keydown", (event) => {
    const inLocalInput = Boolean(event.target?.closest?.("textarea, input, #playground-sheet"));
    const mod = event.ctrlKey || event.metaKey;
    if (event.key === "Alt") peek(true);
    if (event.altKey && !mod && !inLocalInput && (event.key === "ArrowUp" || event.key === "ArrowDown")) {
      event.preventDefault();
      stepStyle(event.key === "ArrowUp" ? -1 : 1);
      return;
    }
    if (event.key === "Escape") {
      if (!$("#template-menu").hidden) {
        event.preventDefault();
        toggleTemplateMenu(false);
        if (phoneLayout.matches) $("#phone-templates").focus({ preventScroll: true });
        return;
      }
      if (phoneLayout.matches && (rulesOpen || $("#app").classList.contains("phone-tools-open"))) {
        event.preventDefault();
        if (rulesOpen) phoneWorkspaceBack();
        else setPhoneDrawer(false, { focus: true });
        return;
      }
      if (rulesOpen) {
        event.preventDefault();
        if (building) closeBuilder();
        else toggleRules(false);
        return;
      }
      if (!$("#selection-bar").hidden) {
        barSuppressedFor = selectionKey();
        hideSelectionBar();
      }
      clearStylePreview();
      return;
    }
    if (event.altKey && /^[1-9]$/.test(event.key) && !inLocalInput) {
      event.preventDefault();
      const style = templateInfo.styles[Number(event.key) - 1];
      if (style) applyStyle(style.name);
    } else if (event.altKey && event.key.toLowerCase() === "p" && !inLocalInput) {
      event.preventDefault();
      cyclePage();
    } else if (mod && !event.altKey && !inLocalInput && ["b", "i", "u"].includes(event.key.toLowerCase())) {
      event.preventDefault();
      const key = event.key.toLowerCase();
      toggleMark(key === "b" ? "bold" : key === "i" ? "italic" : "underline");
    } else if (mod && event.key.toLowerCase() === "s") {
      event.preventDefault();
      flushNativeEdits();
      saveNow();
    } else if (mod && event.key.toLowerCase() === "z" && !inLocalInput) {
      event.preventDefault();
      if (event.shiftKey) redo();
      else undo();
    } else if (mod && event.key.toLowerCase() === "y" && !inLocalInput) {
      event.preventDefault();
      redo();
    }
  });

  window.addEventListener("resize", fitScale);
  phoneLayout.addEventListener("change", () => requestAnimationFrame(sizePlayground));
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

/** Every face bundled in web/fonts (family, weight, style). */
const BUNDLED_FACES = [
  '400 16px "Source Serif 4"',
  'italic 400 16px "Source Serif 4"',
  '600 16px "Source Serif 4"',
  'italic 600 16px "Source Serif 4"',
  '400 16px "Source Sans 3"',
  '600 16px "Source Sans 3"',
];

/**
 * Wait until the bundled faces can be drawn. A cold load otherwise measures
 * its first page with fallback metrics, and every line break after that can
 * differ from a warm reload. The template CSS must already name the families
 * (refreshTemplate) for the faces to be in use. A font that never arrives
 * must not stall the editor, so the wait gives up after a moment.
 */
async function loadBundledFonts() {
  if (!document.fonts?.load) return;
  const loads = BUNDLED_FACES.map((face) => document.fonts.load(face).catch(() => []));
  await Promise.race([
    Promise.all(loads).then(() => document.fonts.ready),
    new Promise((resolve) => setTimeout(resolve, 2000)),
  ]);
}

async function start() {
  const templateStyle = document.createElement("style");
  templateStyle.id = "template-css";
  document.head.appendChild(templateStyle);
  const printStyle = document.createElement("style");
  printStyle.id = "print-css";
  document.head.appendChild(printStyle);
  const libraryStyle = document.createElement("style");
  libraryStyle.id = "library-css";
  document.head.appendChild(libraryStyle);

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
  bindShare();
  // Put the template's faces in use, then wait for them before the first
  // pagination: a cold open must break pages exactly as a warm reload does.
  refreshTemplate();
  await loadBundledFonts();
  afterChange();
  // A face that arrives later (for example an italic first used after a
  // style change) changes line breaks, so measure again once it has loaded.
  document.fonts?.addEventListener("loadingdone", () => {
    if (composing) scheduleIdle();
    else render();
  });
}

await init();
await start();
