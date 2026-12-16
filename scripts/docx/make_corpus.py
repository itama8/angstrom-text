#!/usr/bin/env python3
"""Build the test corpus under docs/<name>/report.omakase.

  report    engineering-report template, ~8 pages, one landscape table page
  proposal  same content re-templated with proposal.template (bigger body 11.5pt/1.45)
  airy      engineering-report with looser leading (Body 1.65, Callout 1.6, headings 1.4):
            line-heights far from the fonts' natural 1.33-1.37em, to stress line spacing
  trim      report with a quote and callout removed and two paragraphs shortened (moves every break)
  long      report with sections 2-4 repeated (new ids) incl. a portrait copy of the table, ~13 pages
"""
import copy, json, pathlib, re, subprocess, sys

HERE = pathlib.Path(__file__).parent
ANGSTROM = pathlib.Path(sys.argv[1])
REPO_TEMPLATES = HERE.parents[1] / "templates"
DOCS = pathlib.Path(sys.argv[2])

def write(name, doc):
    d = DOCS / name
    d.mkdir(parents=True, exist_ok=True)
    (d / "report.omakase").write_text(json.dumps(doc, indent=1, ensure_ascii=False))
    subprocess.run([str(ANGSTROM), "read", str(d / "report.omakase")], check=True, stdout=subprocess.DEVNULL)
    print(f"  {name}: {len(doc['blocks'])} blocks")

def retemplate(name, src_doc_path, rules_text):
    d = DOCS / name
    d.mkdir(parents=True, exist_ok=True)
    rules = d / "rules.template"
    rules.write_text(rules_text)
    out = d / "report.omakase"
    if out.exists(): out.unlink()
    subprocess.run([str(ANGSTROM), "template", str(src_doc_path), str(out), str(rules)], check=True)
    doc = json.loads(out.read_text())
    out.write_text(json.dumps(doc, indent=1, ensure_ascii=False))
    print(f"  {name}: {len(doc['blocks'])} blocks (template applied)")

DOCS.mkdir(parents=True, exist_ok=True)
base_path = DOCS / "report" / "report.omakase"
subprocess.run([sys.executable, str(HERE / "make_doc.py"), str(base_path)], check=True)
base = json.loads(base_path.read_text())
print("  report:", len(base["blocks"]), "blocks")

# proposal: same words, proposal template (roles missing there are migrated by the engine)
retemplate("proposal", base_path, (REPO_TEMPLATES / "proposal.template").read_text())

# airy: looser leading
t = base["template"]
def set_lh(tmpl, role, value):
    pat = re.compile(r"(^" + role + r"\s*\{)([^}]*)\}", re.M)
    m = pat.search(tmpl)
    body = m.group(2)
    if "line-height" in body:
        body = re.sub(r"line-height:\s*[^;]+;", f"line-height: {value};", body)
    else:
        body = body.rstrip() + f"\n  line-height: {value};\n"
    return tmpl[:m.start()] + m.group(1) + body + "}" + tmpl[m.end():]
airy = t
for role, val in (("Body", "1.65"), ("Callout", "1.6"), ("Heading", "1.4"), ("Heading2", "1.45"), ("Reference", "1.5")):
    airy = set_lh(airy, role, val)
retemplate("airy", base_path, airy)

# trim: drop a quote and a callout, shorten two long paragraphs
trim = copy.deepcopy(base)
drop = {b["id"] for b in trim["blocks"] if b["type"] == "paragraph" and b["role"] in ("Quote", "Callout")}
drop = set(sorted(drop)[:2])
trim["blocks"] = [b for b in trim["blocks"] if b["id"] not in drop]
for b in trim["blocks"]:
    if b["type"] == "paragraph" and b["role"] == "Body" and len(b["text"]) > 600:
        sentences = re.split(r"(?<=\.) ", b["text"])
        b["text"] = " ".join(sentences[:-1])
trim["marks"] = [m for m in trim["marks"]
                 if m["from"]["id"] not in drop and
                 m["to"]["offset"] <= len(next(b for b in trim["blocks"] if b["id"] == m["to"]["id"])["text"])]
write("trim", trim)

# long: repeat sections 2-4 (Scope .. Results incl. table, but table in portrait)
long = copy.deepcopy(base)
start = next(i for i, b in enumerate(long["blocks"]) if b.get("role") == "Heading" and "Scope" in b["text"])
end = next(i for i, b in enumerate(long["blocks"]) if b.get("role") == "Heading" and b["text"] == "Analysis")
insert_at = next(i for i, b in enumerate(long["blocks"]) if b.get("role") == "Heading" and "Risks" in b["text"])
dup = []
for b in copy.deepcopy(long["blocks"][start:end]):
    b["id"] = b["id"] + "x"
    b.pop("page", None)
    if b["type"] == "table":
        for row in b["rows"]:
            for c in row:
                if c:
                    for p in c["paragraphs"]: p["id"] += "x"
    elif b["role"].startswith("Heading"):
        b["text"] += " (second campaign)"
    dup.append(b)
long["blocks"] = long["blocks"][:insert_at] + dup + long["blocks"][insert_at:]
write("long", long)
