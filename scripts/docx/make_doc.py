#!/usr/bin/env python3
"""Build report.omakase: a fictional ~8-12 page engineering report."""
import json, pathlib

import sys

TMPL = (pathlib.Path(__file__).resolve().parents[2] / "templates/engineering-report.template").read_text()

blocks = []
def P(role, text, page=None):
    b = {"type": "paragraph", "id": f"p{len(blocks)+1:03d}", "role": role, "text": text}
    if page: b["page"] = page
    blocks.append(b)
    return b["id"]

# ---- Title block
P("Title", "Kestrel-3 Tilt-Compensated Lidar Payload: Field Evaluation Report")
P("Subtitle", "Six-week deployment across coastal and alpine survey corridors, autumn season")
P("Meta", "Prepared for: Northbay Geomatics, Platform Engineering Group")
P("Meta", "Authors: J. Okonkwo (Field Lead), M. Reyes (Sensors), S. Virtanen (Data)")
P("Meta", "Document NBG-2026-114, revision C, 14 November 2026")

# ---- 1 Executive summary
P("Heading", "Executive summary")
P("Body", "This report evaluates the Kestrel-3 tilt-compensated lidar payload across six weeks of "
          "continuous airborne survey work. The evaluation covered 41 sorties, 2,940 linear "
          "kilometres of corridor acquisition, and 18 distinct sites spanning coastal marshland, "
          "forested foothills, and two alpine sectors above 2,100 metres. The purpose of the "
          "trial was to decide whether the payload is ready to replace the leased Kestrel-2 "
          "fleet for the coming survey season, and to expose any failure modes that bench "
          "testing at the Wrenfield hangar could not reach.")
P("Body", "The short answer is that the payload meets its contract accuracy target in 39 of 41 "
          "sorties, and the two misses trace to a single cooling-fan firmware fault that the "
          "vendor patched during week four. Swapped-in units running the patched firmware have "
          "since flown 900 kilometres without a recurrence. Boresight stability, the chief "
          "concern coming out of bench trials, held within 0.8 milliradians across the full "
          "flight envelope, including the deliberately aggressive roll profiles flown at "
          "Cape Row.")
P("Body", "We recommend proceeding with a phased purchase of eight units, contingent on the "
          "firmware fix being formally released and on the training syllabus changes described "
          "in section 7. The remainder of this report sets out the evidence behind that "
          "recommendation, the residual risks we consider worth carrying, and the operating "
          "envelope limits that should be written into the crew handbook.")
P("Finding", "The Kestrel-3 met its 5-centimetre relative accuracy target in 39 of 41 sorties.")
P("Finding", "Both failed sorties trace to cooling-fan firmware v3.1.4, patched in week four.")
P("Recommendation", "Proceed with the phased purchase of eight Kestrel-3 units for the spring season.")
P("Recommendation", "Hold the Kestrel-2 lease through March as a fallback while crews convert.")

# ---- 2 Scope and background
P("Heading", "Scope and background")
P("Body", "Northbay Geomatics flies corridor surveys for coastal erosion monitoring, forestry "
          "inventories, and two provincial avalanche programmes. The work is demanding on "
          "sensors: salt haze and spray near the coast, dense canopy in the foothills, and "
          "rapidly shifting light and temperature in the alpine sectors. The Kestrel-2 fleet, "
          "leased since 2023, has been reliable but slow to fly at high point density, and its "
          "scan head cannot hold calibration through the roll reversals our alpine profiles "
          "require.")
P("Body", "The Kestrel-3 promises a 40 percent faster scan rate, an inertial unit integrated "
          "inside the sensor head rather than the airframe, and active thermal management of "
          "the optical bench. The integration claim matters most: on the Kestrel-2 the lever "
          "arm between inertial unit and scanner had to be re-measured after every hard "
          "landing, a procedure that consumed an average of 45 minutes per turnaround.")
P("Body", "The evaluation plan, agreed with the vendor in September, deliberately paired every "
          "Kestrel-3 sortie with a Kestrel-2 acquisition of the same corridor flown within "
          "thirty minutes. This side-by-side design controls for weather and light, and gives "
          "us difference surfaces rather than bare accuracy claims.")
P("Quote", "The scan head cannot hold calibration through aggressive roll reversals; every "
           "flight after week two was flown with the inertial unit mounted inside the sensor "
           "head, which changed the game entirely. — Field log, 3 October")
P("Heading2", "Sites and flight profiles")
P("Body", "Three site families were flown, each with a purpose-built profile. The coastal "
          "family around Cape Row emphasises low altitude and spray tolerance, flown at 120 "
          "metres above ground in overlapping racetrack patterns. The foothill family near "
          "Wrenfield tests canopy penetration with slow, high-density lines at 220 metres. "
          "The alpine family at Kelso Pass stresses thermal and roll performance with spiral "
          "ascents, cliff-hugging lines, and descents that drop 700 metres in two minutes.")
P("Point", "Cape Row: 14 sorties, 620 km, low-altitude spray and salt-haze exposure.")
P("Point", "Wrenfield foothills: 16 sorties, 1,140 km, canopy penetration at high density.")
P("Point", "Kelso Pass alpine: 11 sorties, 1,180 km, thermal swings and roll reversals.")
P("Point", "All sites: paired Kestrel-2 comparison flights within a 30-minute window.")
P("Callout", "Crew note: the Kestrel-3 transit case exceeds the Cessna 206 cargo door opening "
             "by four centimetres. Field crews built a soft sling workaround; a revised case "
             "is on the vendor's drawing board but not yet scheduled for delivery.")

# ---- 3 Methods
P("Heading", "Methods and instrumentation")
P("Body", "Each sortie produced a raw point cloud, a boresight solution, and a geolocated "
          "product at the contractual two-centimetre posting. Ground truth came from 62 "
          "surveyed checkpoints per site family, measured with a robotic total station tied "
          "to the provincial network, plus 14 permanently monumented profiles at Cape Row "
          "that have been re-measured every autumn since 2019. Accuracy is reported as the "
          "root-mean-square vertical error against checkpoints, the standard the contract "
          "uses for acceptance.")
P("Body", "Boresight drift was monitored by flying a calibration ribbon over the Wrenfield "
          "airstrip at the start and end of every sortie. The ribbon is marked with 40 "
          "chequerboard targets surveyed to three millimetres, which resolves angular drift "
          "to about a tenth of a milliradian. Thermal state of the optical bench came from "
          "the payload's own telemetry bus, logged at one hertz and time-synced to the "
          "flight-management record.")
P("Heading2", "Data reduction pipeline")
P("Body", "Point clouds were processed in the standard Northbay pipeline with no special "
          "handling for either sensor: trajectory solve, boresight apply, classification, "
          "surface model, and checkpoint differencing. Keeping the pipeline identical between "
          "the paired flights is what makes the difference surfaces meaningful; any vendor "
          "side-processing would have been a confound we could not afford.")
P("Point", "Trajectory and boresight solve: vendor toolkit 2.4, identical settings both fleets.")
P("Point", "Classification and surface models: Northbay pipeline, autumn release.")
P("Point", "Checkpoint differencing: automated, with a 10 percent manual audit sample.")
P("Body", "One deliberate deviation: for the alpine sorties we ran the classifier in its "
          "conservative mode, which retains more low-confidence ground points on scree. This "
          "was applied to both fleets equally and flagged in every affected product so that "
          "downstream users can filter consistently.")

# ---- 4 Results (long paragraphs, figure/table, landscape table section)
P("Heading", "Results")
P("Body", "Accuracy results were strong and, more tellingly, uniform. Across the 39 clean "
          "sorties the Kestrel-3's root-mean-square vertical error against checkpoints never "
          "exceeded 3.8 centimetres and averaged 2.6 centimetres, against a contract ceiling "
          "of 5 centimetres. The paired Kestrel-2 flights averaged 3.1 centimetres on the "
          "same corridors. The improvement is modest on open coastal ground, where both "
          "sensors are comfortably inside specification, and largest in the foothills, where "
          "the Kestrel-3's higher point density over bare-earth patches under canopy cut the "
          "checkpoint error by roughly a fifth. No single site family degraded the fleet "
          "average, which is the pattern we most wanted to see: a sensor that is accurate "
          "only in benign conditions would have shown as a site-correlated error structure, "
          "and none is visible in the data.")
P("Body", "Boresight stability exceeded expectations. Drift across a sortie, measured ribbons "
          "apart, stayed under 0.8 milliradians in every flight including the deliberate "
          "aggressive roll profiles at Kelso Pass, and showed no correlation with the "
          "40-degree-celsius thermal swings the alpine descents induce. The Kestrel-2, by "
          "comparison, required a boresight re-solve after every sortie at Kelso Pass and "
          "drifted past 1.5 milliradians in three of the eleven paired flights. The "
          "integrated inertial unit also removed the post-landing lever-arm measurement "
          "entirely; turnarounds shortened by 40 minutes on average, which over a season "
          "is worth roughly one extra sortie per crew per week.")
P("FigureCaption", "Point density over bare-earth patches under canopy, Wrenfield block D, "
                   "paired flights. Kestrel-3 left, Kestrel-2 right, same posting interval.")
P("Body", "The failures are as informative as the successes. Both missed sorties occurred in "
          "week two, at Cape Row and Kelso Pass, and in both the optical bench temperature "
          "climbed past its governor limit and the scanner dropped to its protective half-rate "
          "mode for the middle third of the flight. The telemetry log shows the cooling fan "
          "duty cycle pinned at 100 percent for the preceding nine minutes with the bench "
          "still warming, which is the signature of a fan-control firmware bug rather than "
          "inadequate hardware. The vendor's v3.1.5 patch, flown from week four onward, "
          "keeps the duty cycle under 70 percent in the same thermal profiles, and the 900 "
          "kilometres flown since have been clean.")
P("Finding", "Optical bench overtemperature events traced to fan-control firmware, not hardware capacity.")
P("Heading2", "Sortie and accuracy summary")
P("TableCaption", "Sortie-level summary by site family and platform")
# Landscape table (page kind change)
tid = f"t{len(blocks)+1:03d}"
cols = ["Site family", "Platform", "Sorties", "Line km", "RMS vertical (cm)", "Boresight drift (mrad)", "Notes"]
widths = [110.0, 120.0, 90.0, 100.0, 140.0, 150.0, 220.0]
rows = [
    ("Cape Row", "Kestrel-3", "14", "620", "2.4", "0.5", "Includes both week-two overtemperature events"),
    ("Cape Row", "Kestrel-2", "14", "620", "2.9", "0.9", "Paired baseline"),
    ("Wrenfield", "Kestrel-3", "16", "1140", "2.3", "0.6", "Best canopy-penetration margins"),
    ("Wrenfield", "Kestrel-2", "16", "1140", "3.0", "1.0", "Paired baseline"),
    ("Kelso Pass", "Kestrel-3", "11", "1180", "3.2", "0.8", "Full envelope flown after patch"),
    ("Kelso Pass", "Kestrel-2", "11", "1180", "3.4", "1.5", "Three sorties exceeded 1.5 mrad"),
    ("All sites", "Kestrel-3", "41", "2940", "2.6", "0.8", "39 of 41 within contract"),
    ("All sites", "Kestrel-2", "41", "2940", "3.1", "1.2", "Leased fleet baseline"),
]
cell_id = [0]
def cell(text):
    cell_id[0] += 1
    return {"rowSpan": 1, "colSpan": 1, "paragraphs": [{"id": f"c{cell_id[0]:03d}", "role": "Note", "text": text}]}
tbl = {
    "type": "table", "id": tid, "page": "Landscape",
    "widths": widths,
    "freeze": {"rows": 1, "columns": 0},
    "rows": [[cell(c) for c in cols]] + [[cell(c) for c in r] for r in rows],
}
blocks.append(tbl)
P("Caption", "RMS vertical error is measured against 62 surveyed checkpoints per site family. "
             "Boresight drift is ribbons-apart, per sortie, maximum absolute value.", page="Landscape")
P("Body", "Read as a whole, the table supports two conclusions. First, the Kestrel-3's edge "
          "is not a single spectacular number but a tightening of the worst case: its worst "
          "site family average beats the Kestrel-2's best. Second, the boresight column "
          "separates the platforms more sharply than accuracy does, and boresight is what "
          "drives turnaround time and rework in production.")
P("Heading3", "Density and coverage under canopy")
P("Body", "Under canopy the effective ground density of the Kestrel-3 averaged 18 points per "
          "square metre against 12 for the Kestrel-2 at matched flight speeds. The gain comes "
          "from the faster scan rate rather than a narrower beam, so it survives sloped "
          "ground and partial canopy gaps where pulse counts used to be spread thin. For the "
          "avalanche programmes, whose models choke on bare-earth holes under krummholz, this "
          "is close to a first-order improvement, and we expect it to shorten the autumn "
          "acquisition window at Kelso Pass by about a week.")
P("Heading3", "Thermal behaviour")
P("Body", "Telemetry across all 41 sorties shows the optical bench holding its setpoint to "
          "within 1.2 degrees celsius from engine start to power-down, once the fan firmware "
          "is patched. Pre-patch behaviour followed a sawtooth: the bench overshot by up to "
          "4 degrees before the fan caught up, and the overshoot scaled with the ambient "
          "temperature at start. The lesson for winter operations is to pre-warm the payload "
          "in the heated case for the full fifteen minutes rather than the five the quick "
          "start guide suggests; we have written that into the crew handbook changes in "
          "section 7.")

# ---- 5 Analysis
P("Heading", "Analysis")
P("Body", "The paired-flight design lets us attribute the accuracy gains with more confidence "
          "than a fleet trial would. Because both platforms saw the same weather, ground "
          "conditions, and processing pipeline, the difference surfaces isolate sensor "
          "behaviour. Those surfaces show the Kestrel-3 advantage concentrated exactly where "
          "physics says it should be: low grazing angles under canopy and steep terrain in "
          "the alpine spirals, both regimes where the faster scan accumulates enough returns "
          "at difficult angles to beat classification noise.")
P("Body", "The turnaround arithmetic deserves emphasis. The Kestrel-2 lever-arm measurement "
          "consumed 45 minutes per landing and, more painfully, could not be parallelised "
          "with refuelling because it pins the aircraft. Removing it, plus the faster "
          "pre-flight of the integrated head, cut median turnaround from 96 to 51 minutes. "
          "Over a 90-sortie season that is roughly 70 crew-hours returned to surveying, worth "
          "about one sortie per crew-week. In a season that is routinely weather-limited, "
          "recovering that much calendar is often the difference between delivering the "
          "autumn programme and deferring blocks to spring.")
P("Quote", "The aircraft used to belong to the calibration ritual between flights. Now it "
           "belongs to the survey. — Wrenfield base manager, week five review")
P("Finding", "Median turnaround fell from 96 to 51 minutes with the integrated inertial head.")
P("Body", "Residual concerns are operational rather than metrological. The transit case door "
          "clearance problem noted earlier is a daily irritant with a sling workaround that "
          "crews tolerate but should not have to. The payload's power draw peaks at 640 "
          "watts during the first ninety seconds of the scan head spin-up, which is inside "
          "the Cessna 206 alternator budget only if the aircraft heater is staged off first; "
          "crews have adopted this as habit but it deserves a formal checklist line.")

# ---- 6 Risks
P("Heading", "Risks and mitigations")
P("Point", "Firmware regression: v3.1.5 is a field patch, not yet a formal release. Mitigation: "
           "hold purchase milestone two until the release candidate is flown for 200 km.")
P("Point", "Transit case: four-centimetre door interference. Mitigation: soft sling now; revised "
           "case requested as a purchase condition.")
P("Point", "Alternator budget: 640 W spin-up peak. Mitigation: heater staging written into the "
           "start checklist.")
P("Point", "Spares: only two loaner scan heads exist nationally. Mitigation: negotiate a 48-hour "
           "swap commitment in the purchase agreement.")
P("Point", "Training: inertial integration changes the pre-flight flow. Mitigation: syllabus "
           "changes drafted, see section 7.")
P("Callout", "None of the residual risks are accuracy risks. The sensor has demonstrated its "
             "metrology; what remains is fitting it into the operation without friction.")

# ---- 7 Recommendations
P("Heading", "Recommendations and crew handbook changes")
P("Recommendation", "Purchase eight Kestrel-3 units, delivery phased two per month from January.")
P("Recommendation", "Release the Kestrel-2 lease at the end of March, after conversion flying completes.")
P("Recommendation", "Make the formal v3.1.5 firmware release a condition of milestone two payment.")
P("Recommendation", "Add pre-warm and heater-staging lines to the start checklist with the spring revision.")
P("Recommendation", "Adopt the revised transit case as a deliverable in the purchase agreement.")
P("Body", "The conversion syllabus changes are minor but should not be skipped. The pre-flight "
          "flow loses the lever-arm measurement and gains a fifteen-minute pre-warm with a "
          "telemetry confirm step; the shutdown flow gains a fan-cooldown wait that crews "
          "will be tempted to truncate on cold ramps. Both changes are written into the draft "
          "syllabus circulated with this report, and conversion flying is scheduled for the "
          "last two weeks of March at Wrenfield.")

# ---- 8 Conclusion
P("Heading", "Conclusion")
P("Body", "The Kestrel-3 did the thing evaluation trials rarely allow: it failed in a way that "
          "was fully diagnosable from telemetry, was fixed in the field, and then ran clean "
          "for the remainder of the season. Accuracy is inside contract with margin in every "
          "site family, boresight stability has removed the calibration ritual that bounded "
          "our daily sortie count, and the residual issues are contractual and ergonomic "
          "rather than technical. We are comfortable recommending the fleet conversion "
          "proceed.")

# ---- References
P("Heading", "References")
P("Reference", "Okonkwo, J., Reyes, M., and Virtanen, S. (2026). Kestrel-3 integration flight "
               "notes, weeks 1-3. Northbay Geomatics internal series NBG-FN-2026.")
P("Reference", "Provincial Geodetic Authority (2024). Specifications for airborne corridor "
               "surveys, 5th edition. Publication PGA-114.")
P("Reference", "Vendor of record (2026). Kestrel-3 operator and maintenance manual, firmware "
               "v3.1.4/3.1.5 errata sheet.")
P("Reference", "Wrenfield Base Operations (2026). Turnaround timing logs, autumn season. "
               "Northbay Geomatics flight operations archive.")
P("Reference", "Cape Row Erosion Programme (2019-2026). Monumented profile re-measurement "
               "record. Coastal monitoring archive, volumes 4-11.")

by_id = {b["id"]: b for b in blocks if b["type"] == "paragraph"}
def rng(pid, needle, kind):
    t = by_id[pid]["text"]; off = t.index(needle)
    return {"kind": kind, "from": {"id": pid, "offset": off}, "to": {"id": pid, "offset": off + len(needle)}}

marks = [
    rng(next(b["id"] for b in blocks if b["type"]=="paragraph" and "39 of 41" in b["text"] and "contract accuracy" in b["text"]), "39 of 41", "bold"),
    rng(next(b["id"] for b in blocks if b["type"]=="paragraph" and "phased purchase of eight units" in b["text"]), "phased purchase of eight units", "italic"),
    rng(next(b["id"] for b in blocks if b["type"]=="paragraph" and "firmware fix" in b["text"]), "firmware fix", "underline"),
    rng(next(b["id"] for b in blocks if b["type"] == "paragraph" and b["role"] == "Body" and "0.8 milliradians" in b["text"]), "0.8 milliradians", "underline"),
    rng(next(b["id"] for b in blocks if b["type"] == "paragraph" and b["role"] == "Body" and "96 to 51 minutes" in b["text"]), "96 to 51 minutes", "bold"),
    rng(next(b["id"] for b in blocks if b["type"] == "paragraph" and b["role"] == "Body" and "18 points per square metre" in b["text"]), "18 points per square metre", "bold"),
]

doc = {"version": 2, "template": TMPL, "blocks": blocks, "marks": marks}
out = pathlib.Path(sys.argv[1])
out.parent.mkdir(parents=True, exist_ok=True)
out.write_text(json.dumps(doc, indent=1, ensure_ascii=False))
print(f"wrote {out} with {len(blocks)} blocks, {len(marks)} marks")
