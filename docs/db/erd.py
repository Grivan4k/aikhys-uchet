import json, subprocess, sys, html
from PIL import ImageFont
from model import TABLES as ALL, BYNAME, check_1nf
OUT = sys.argv[1] if len(sys.argv) > 1 else "erd"
SUB = sys.argv[2].split(",") if len(sys.argv) > 2 else None
TABLES = [t for t in ALL if SUB is None or t["name"] in SUB]
INCL = {t["name"] for t in TABLES}

FR = "/usr/share/fonts/truetype/liberation/LiberationSans-Regular.ttf"
FB = "/usr/share/fonts/truetype/liberation/LiberationSans-Bold.ttf"
FS = 13
ROW = 20
HEAD = 40
PAD = 8
fr = ImageFont.truetype(FR, FS)
fb = ImageFont.truetype(FB, FS)
fh = ImageFont.truetype(FB, 14)
fs = ImageFont.truetype(FR, 12)


def tw(font, s):
    return font.getlength(s)


def node_geom(t):
    kw = max(tw(fb, f["key"]) for f in t["fields"]) if any(f["key"] for f in t["fields"]) else 0
    kw = max(kw, 30) + 2 * PAD
    nw = max(tw(fb if "PK" in f["key"] else fr, f["name"]) for f in t["fields"]) + 2 * PAD
    yw = max(tw(fr, f["type"]) for f in t["fields"]) + 2 * PAD
    rows = list(t["fields"])
    vals = t.get("values", [])
    width = kw + nw + yw
    width = max(width, tw(fh, t["name"]) + 2 * PAD, tw(fs, t["ru"]) + 2 * PAD)
    if vals:
        width = max(width, max(tw(fr, "– " + v) for v in vals) + 2 * PAD, tw(fb, "Значения:") + 2 * PAD)
    h = HEAD + ROW * len(rows) + (ROW * (len(vals) + 1) + 6 if vals else 0)
    return dict(w=round(width), h=h, kw=kw, nw=nw, yw=yw)


geo = {t["name"]: node_geom(t) for t in TABLES}
nodes, edges = [], []
for t in TABLES:
    g = geo[t["name"]]
    ports = []
    for i, f in enumerate(t["fields"]):
        y = HEAD + ROW * i + ROW / 2
        if "PK" in f["key"]:
            ports.append({"id": "%s.%s.E" % (t["name"], f["name"]), "x": g["w"], "y": y, "width": 0, "height": 0,
                          "layoutOptions": {"elk.port.side": "EAST"}})
        if f["ref"] and f["ref"] in INCL:
            ports.append({"id": "%s.%s.W" % (t["name"], f["name"]), "x": 0, "y": y, "width": 0, "height": 0,
                          "layoutOptions": {"elk.port.side": "WEST"}})
            ref_pk = [x for x in BYNAME[f["ref"]]["fields"] if "PK" in x["key"]][0]["name"]
            edges.append({"id": "e%d" % len(edges), "sources": ["%s.%s.E" % (f["ref"], ref_pk)],
                          "targets": ["%s.%s.W" % (t["name"], f["name"])]})
    nodes.append({"id": t["name"], "width": g["w"], "height": g["h"], "ports": ports,
                  "layoutOptions": {"elk.portConstraints": "FIXED_POS"}})
graph = {"id": "root", "layoutOptions": {
    "elk.algorithm": "layered", "elk.direction": "RIGHT", "elk.edgeRouting": "ORTHOGONAL",
    "elk.layered.spacing.nodeNodeBetweenLayers": "70", "elk.spacing.nodeNode": "28",
    "elk.layered.spacing.edgeNodeBetweenLayers": "22", "elk.spacing.edgeEdge": "9",
    "elk.layered.nodePlacement.strategy": "NETWORK_SIMPLEX",
    "elk.layered.crossingMinimization.semiInteractive": "false",
    "elk.padding": "[top=30,left=30,bottom=70,right=30]"},
    "children": nodes, "edges": edges}
json.dump(graph, open("graph.json", "w"))
subprocess.run(["node", "-e", """
const ELK=require('elkjs'); const fs=require('fs');
new ELK().layout(JSON.parse(fs.readFileSync('graph.json'))).then(r=>fs.writeFileSync('layout.json',JSON.stringify(r)));
"""], check=True)
L = json.load(open("layout.json"))
pos = {n["id"]: n for n in L["children"]}

# ---- проверки ----
errs = check_1nf()
for e in L["edges"]:
    for s in e["sections"]:
        pts = [s["startPoint"]] + s.get("bendPoints", []) + [s["endPoint"]]
        for a, b in zip(pts, pts[1:]):
            if abs(a["x"] - b["x"]) > 0.5 and abs(a["y"] - b["y"]) > 0.5:
                errs.append("диагональ " + e["id"])
        if not pts[0]["x"] < pts[-1]["x"]:
            errs.append("связь не слева направо " + e["id"])
        for a, b in zip(pts, pts[1:]):
            x0, x1 = sorted((a["x"], b["x"])); y0, y1 = sorted((a["y"], b["y"]))
            for nid, n in pos.items():
                if x1 > n["x"] + 1 and x0 < n["x"] + n["width"] - 1 and y1 > n["y"] + 1 and y0 < n["y"] + n["height"] - 1:
                    errs.append("линия через таблицу %s (%s)" % (nid, e["id"]))
    src = e["sources"][0].split(".")[0]; dst = e["targets"][0].split(".")[0]
    if not pos[src]["x"] < pos[dst]["x"]:
        errs.append("таблица 1 не левее М: %s -> %s" % (src, dst))
print("Проверки:", "ok" if not errs else errs)

W, H = L["width"], L["height"]
o = ['<svg xmlns="http://www.w3.org/2000/svg" width="%d" height="%d" viewBox="0 0 %d %d" font-family="Liberation Sans">' % (W, H, W, H),
     '<rect width="100%" height="100%" fill="white"/>']
for e in L["edges"]:
    for s in e["sections"]:
        pts = [s["startPoint"]] + s.get("bendPoints", []) + [s["endPoint"]]
        o.append('<polyline points="%s" fill="none" stroke="black" stroke-width="1.2"/>' % " ".join("%.1f,%.1f" % (p["x"], p["y"]) for p in pts))
        a = pts[0]; b = pts[-1]
        # 1: поперечная черта у начала
        o.append('<line x1="%.1f" y1="%.1f" x2="%.1f" y2="%.1f" stroke="black" stroke-width="1.4"/>' % (a["x"] + 7, a["y"] - 6, a["x"] + 7, a["y"] + 6))
        o.append('<text x="%.1f" y="%.1f" font-size="11">1</text>' % (a["x"] + 3, a["y"] - 8))
        # М: воронья лапка у конца
        for dy in (-6, 0, 6):
            o.append('<line x1="%.1f" y1="%.1f" x2="%.1f" y2="%.1f" stroke="black" stroke-width="1.2"/>' % (b["x"] - 10, b["y"], b["x"], b["y"] + dy))
        o.append('<text x="%.1f" y="%.1f" font-size="11">М</text>' % (b["x"] - 14, b["y"] - 8))
for t in TABLES:
    n = pos[t["name"]]; g = geo[t["name"]]
    x, y = n["x"], n["y"]
    o.append('<rect x="%.1f" y="%.1f" width="%d" height="%d" fill="white" stroke="black" stroke-width="1.4"/>' % (x, y, g["w"], g["h"]))
    o.append('<rect x="%.1f" y="%.1f" width="%d" height="%d" fill="#e8e8e8" stroke="black" stroke-width="1.4"/>' % (x, y, g["w"], HEAD))
    o.append('<text x="%.1f" y="%.1f" font-size="14" font-weight="bold" text-anchor="middle">%s</text>' % (x + g["w"] / 2, y + 17, t["name"]))
    o.append('<text x="%.1f" y="%.1f" font-size="12" text-anchor="middle">%s</text>' % (x + g["w"] / 2, y + 33, html.escape(t["ru"])))
    o.append('<line x1="%.1f" y1="%.1f" x2="%.1f" y2="%.1f" stroke="black" stroke-width="0.8"/>' % (x + g["kw"], y + HEAD, x + g["kw"], y + HEAD + ROW * len(t["fields"])))
    for i, f in enumerate(t["fields"]):
        ry = y + HEAD + ROW * i
        bold = ' font-weight="bold"' if "PK" in f["key"] else ""
        if i:
            o.append('<line x1="%.1f" y1="%.1f" x2="%.1f" y2="%.1f" stroke="#999" stroke-width="0.6"/>' % (x, ry, x + g["w"], ry))
        o.append('<text x="%.1f" y="%.1f" font-size="13" font-weight="bold">%s</text>' % (x + PAD, ry + 14, f["key"]))
        o.append('<text x="%.1f" y="%.1f" font-size="13"%s>%s</text>' % (x + g["kw"] + PAD, ry + 14, bold, f["name"]))
        o.append('<text x="%.1f" y="%.1f" font-size="13">%s</text>' % (x + g["kw"] + g["nw"] + PAD, ry + 14, f["type"]))
    vals = t.get("values", [])
    if vals:
        vy = y + HEAD + ROW * len(t["fields"])
        o.append('<line x1="%.1f" y1="%.1f" x2="%.1f" y2="%.1f" stroke="black" stroke-width="1"/>' % (x, vy, x + g["w"], vy))
        o.append('<text x="%.1f" y="%.1f" font-size="13" font-weight="bold">Значения:</text>' % (x + PAD, vy + 16))
        for j, v in enumerate(vals):
            o.append('<text x="%.1f" y="%.1f" font-size="13">– %s</text>' % (x + PAD, vy + 16 + ROW * (j + 1), html.escape(v)))
# легенда
ly = H - 40
o.append('<text x="30" y="%d" font-size="13"><tspan font-weight="bold">PK</tspan> – первичный ключ   <tspan font-weight="bold">FK</tspan> – внешний ключ</text>' % (ly + 4))
o.append('<line x1="330" y1="%d" x2="420" y2="%d" stroke="black" stroke-width="1.2"/>' % (ly, ly))
o.append('<line x1="337" y1="%d" x2="337" y2="%d" stroke="black" stroke-width="1.4"/>' % (ly - 6, ly + 6))
for dy in (-6, 0, 6):
    o.append('<line x1="410" y1="%d" x2="420" y2="%d" stroke="black" stroke-width="1.2"/>' % (ly, ly + dy))
o.append('<text x="430" y="%d" font-size="13">связь «один ко многим» (1 – М)</text>' % (ly + 4))
o.append("</svg>")
open(OUT + ".svg", "w", encoding="utf-8").write("\n".join(o))
subprocess.run(["rsvg-convert", "-z", "3", "-o", OUT + ".png", OUT + ".svg"], check=True)

# ---- draw.io ----
cells = []
for t in TABLES:
    n = pos[t["name"]]; g = geo[t["name"]]
    rows = "".join("<tr><td><b>%s</b></td><td>%s</td><td>%s</td></tr>" % (f["key"], ("<b>%s</b>" % f["name"]) if "PK" in f["key"] else f["name"], f["type"]) for f in t["fields"])
    vals = "".join("<br>– %s" % v for v in t.get("values", []))
    val = '<div style="text-align:center;background:#e8e8e8"><b>%s</b><br>%s</div><table style="width:100%%;font-size:12px">%s</table>%s' % (
        t["name"], t["ru"], rows, ("<b>Значения:</b>" + vals) if vals else "")
    cells.append('<mxCell id="%s" value="%s" style="rounded=0;whiteSpace=wrap;html=1;verticalAlign=top;align=left;fontFamily=Liberation Sans;fontSize=12;" vertex="1" parent="1"><mxGeometry x="%.0f" y="%.0f" width="%d" height="%d" as="geometry"/></mxCell>'
                 % (t["name"], html.escape(val), n["x"], n["y"], g["w"], g["h"]))
for e in L["edges"]:
    s = e["sections"][0]
    src = e["sources"][0].split(".")[0]; dst = e["targets"][0].split(".")[0]
    sp, ep = s["startPoint"], s["endPoint"]
    ns, nd = pos[src], pos[dst]
    pts = "".join('<mxPoint x="%.1f" y="%.1f"/>' % (p["x"], p["y"]) for p in s.get("bendPoints", []))
    cells.append('<mxCell id="%s" style="edgeStyle=none;rounded=0;html=1;startArrow=ERmandOne;endArrow=ERmany;startFill=0;endFill=0;exitX=1;exitY=%.4f;exitDx=0;exitDy=0;entryX=0;entryY=%.4f;entryDx=0;entryDy=0;" edge="1" parent="1" source="%s" target="%s"><mxGeometry relative="1" as="geometry"><Array as="points">%s</Array></mxGeometry></mxCell>'
                 % (e["id"], (sp["y"] - ns["y"]) / geo[src]["h"], (ep["y"] - nd["y"]) / geo[dst]["h"], src, dst, pts))
xml = '<mxfile host="drawio"><diagram name="ERD" id="erd"><mxGraphModel dx="%d" dy="%d" grid="1" gridSize="10" page="0"><root><mxCell id="0"/><mxCell id="1" parent="0"/>%s</root></mxGraphModel></diagram></mxfile>' % (W, H, "".join(cells))
open(OUT + ".drawio", "w", encoding="utf-8").write(xml)
import xml.dom.minidom; xml.dom.minidom.parse(OUT + ".drawio")
print("size", W, H, "edges", len(L["edges"]))
