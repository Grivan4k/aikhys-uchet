"""Рисование UML-диаграмм (прецеденты, деятельность, последовательность) в PNG и draw.io."""
import html, math
import cairocffi as cairo

FONT = "Liberation Serif"
S = 2


class D:
    def __init__(self, w, h):
        self.w, self.h = w, h
        self.items = []   # (kind, dict)

    # --- элементы ---
    def action(self, cx, cy, text, w=300, h=60):
        self.items.append(("action", dict(x=cx - w / 2, y=cy - h / 2, w=w, h=h, text=text)))
        return dict(cx=cx, cy=cy, w=w, h=h, l=cx - w / 2, r=cx + w / 2, t=cy - h / 2, b=cy + h / 2)

    def box(self, cx, cy, text, w=220, h=50, bold=False):
        self.items.append(("box", dict(x=cx - w / 2, y=cy - h / 2, w=w, h=h, text=text, bold=bold)))
        return dict(cx=cx, cy=cy, l=cx - w / 2, r=cx + w / 2, t=cy - h / 2, b=cy + h / 2)

    def decision(self, cx, cy, s=34):
        self.items.append(("diamond", dict(cx=cx, cy=cy, s=s)))
        return dict(cx=cx, cy=cy, l=cx - s, r=cx + s, t=cy - s, b=cy + s)

    def start(self, cx, cy):
        self.items.append(("start", dict(cx=cx, cy=cy)))
        return dict(cx=cx, cy=cy, b=cy + 14, t=cy - 14)

    def end(self, cx, cy):
        self.items.append(("end", dict(cx=cx, cy=cy)))
        return dict(cx=cx, cy=cy, t=cy - 16)

    def usecase(self, cx, cy, text, w=290, h=64):
        self.items.append(("ellipse", dict(cx=cx, cy=cy, w=w, h=h, text=text)))
        return dict(cx=cx, cy=cy, l=cx - w / 2, r=cx + w / 2, t=cy - h / 2, b=cy + h / 2)

    def actor(self, cx, cy, label):
        self.items.append(("actor", dict(cx=cx, cy=cy, text=label)))
        return dict(cx=cx, cy=cy, r=cx + 25, l=cx - 25, b=cy + 60, t=cy - 60)

    def frame(self, x, y, w, h, title, tag=None):
        self.items.insert(0, ("frame", dict(x=x, y=y, w=w, h=h, text=title, tag=tag)))

    def rect(self, x, y, w, h, dash=False):
        self.items.append(("rect", dict(x=x, y=y, w=w, h=h, dash=dash)))

    def label(self, x, y, text, align="left", size=18, italic=False, bold=False, bg=False):
        self.items.append(("label", dict(x=x, y=y, text=text, align=align, size=size, italic=italic, bold=bold, bg=bg)))

    def arrow(self, *pts, head="filled", dash=False, label=None, lx=None, ly=None, align="left", size=17):
        self.items.append(("arrow", dict(pts=[tuple(p) for p in pts], head=head, dash=dash)))
        if label:
            self.label(lx, ly, label, align, size)

    def line(self, *pts, dash=False):
        self.arrow(*pts, head="none", dash=dash)

    # --- вывод ---
    def png(self, path):
        surf = cairo.ImageSurface(cairo.FORMAT_RGB24, int(self.w * S), int(self.h * S))
        c = cairo.Context(surf)
        c.scale(S, S)
        c.set_source_rgb(1, 1, 1); c.paint(); c.set_source_rgb(0, 0, 0)
        for k, d in self.items:
            c.new_path()
            getattr(self, "_" + k)(c, d)
            c.new_path()
        surf.write_to_png(path)

    def _text(self, c, x, y, text, size=18, align="center", bold=False, italic=False, valign="top"):
        c.select_font_face(FONT, 1 if italic else 0, 1 if bold else 0)
        c.set_font_size(size)
        lines = text.split("\n"); lh = size * 1.2
        if valign == "middle":
            y = y - len(lines) * lh / 2
        for i, ln in enumerate(lines):
            w = c.text_extents(ln)[4]
            tx = x if align == "left" else (x - w if align == "right" else x - w / 2)
            c.move_to(tx, y + size * 0.95 + i * lh)
            c.show_text(ln)
        c.new_path()

    def _action(self, c, d):
        r = 14; x, y, w, h = d["x"], d["y"], d["w"], d["h"]
        c.new_sub_path()
        c.arc(x + w - r, y + r, r, -math.pi / 2, 0); c.arc(x + w - r, y + h - r, r, 0, math.pi / 2)
        c.arc(x + r, y + h - r, r, math.pi / 2, math.pi); c.arc(x + r, y + r, r, math.pi, 1.5 * math.pi)
        c.close_path(); c.set_source_rgb(1, 1, 1); c.fill_preserve(); c.set_source_rgb(0, 0, 0); c.set_line_width(1.6); c.stroke()
        self._text(c, x + w / 2, y + h / 2, d["text"], 18, valign="middle")

    def _box(self, c, d):
        c.rectangle(d["x"], d["y"], d["w"], d["h"]); c.set_source_rgb(1, 1, 1); c.fill_preserve()
        c.set_source_rgb(0, 0, 0); c.set_line_width(1.6); c.stroke()
        self._text(c, d["x"] + d["w"] / 2, d["y"] + d["h"] / 2, d["text"], 18, bold=d["bold"], valign="middle")

    def _diamond(self, c, d):
        cx, cy, s = d["cx"], d["cy"], d["s"]
        c.move_to(cx, cy - s); c.line_to(cx + s, cy); c.line_to(cx, cy + s); c.line_to(cx - s, cy); c.close_path()
        c.set_source_rgb(1, 1, 1); c.fill_preserve(); c.set_source_rgb(0, 0, 0); c.set_line_width(1.6); c.stroke()

    def _start(self, c, d):
        c.arc(d["cx"], d["cy"], 14, 0, 2 * math.pi); c.fill()

    def _end(self, c, d):
        c.arc(d["cx"], d["cy"], 16, 0, 2 * math.pi); c.set_line_width(1.8); c.stroke()
        c.new_path(); c.arc(d["cx"], d["cy"], 10, 0, 2 * math.pi); c.fill()

    def _ellipse(self, c, d):
        c.save(); c.translate(d["cx"], d["cy"]); c.scale(d["w"] / 2, d["h"] / 2)
        c.arc(0, 0, 1, 0, 2 * math.pi); c.restore()
        c.set_source_rgb(1, 1, 1); c.fill_preserve(); c.set_source_rgb(0, 0, 0); c.set_line_width(1.6); c.stroke()
        self._text(c, d["cx"], d["cy"], d["text"], 18, valign="middle")

    def _actor(self, c, d):
        x, y = d["cx"], d["cy"]
        c.set_line_width(2)
        c.new_path()
        c.arc(x, y - 45, 14, 0, 2 * math.pi); c.stroke()
        c.move_to(x, y - 31); c.line_to(x, y + 15); c.stroke()
        c.move_to(x - 25, y - 15); c.line_to(x + 25, y - 15); c.stroke()
        c.move_to(x, y + 15); c.line_to(x - 20, y + 50); c.stroke()
        c.move_to(x, y + 15); c.line_to(x + 20, y + 50); c.stroke()
        self._text(c, x, y + 56, d["text"], 18)

    def _frame(self, c, d):
        c.set_line_width(1.6); c.rectangle(d["x"], d["y"], d["w"], d["h"]); c.stroke()
        if d["tag"]:
            c.select_font_face(FONT, 0, 1); c.set_font_size(17)
            tw = c.text_extents(d["tag"])[4] + 16
            c.move_to(d["x"], d["y"] + 28); c.line_to(d["x"] + tw, d["y"] + 28); c.line_to(d["x"] + tw + 10, d["y"] + 18)
            c.line_to(d["x"] + tw + 10, d["y"]); c.stroke()
            self._text(c, d["x"] + 8, d["y"] + 4, d["tag"], 17, "left", bold=True)
            if d["text"]:
                self._text(c, d["x"] + tw + 20, d["y"] + 4, d["text"], 17, "left")
        else:
            self._text(c, d["x"] + d["w"] / 2, d["y"] + 8, d["text"], 20, bold=True)

    def _rect(self, c, d):
        c.set_line_width(1.2)
        if d["dash"]:
            c.set_dash([6, 4])
        c.rectangle(d["x"], d["y"], d["w"], d["h"]); c.set_source_rgb(1, 1, 1); c.fill_preserve(); c.set_source_rgb(0, 0, 0); c.stroke(); c.set_dash([])

    def _label(self, c, d):
        if d.get("bg"):
            c.select_font_face(FONT, 0, 1 if d["bold"] else 0); c.set_font_size(d["size"])
            lines = d["text"].split("\n"); w = max(c.text_extents(l)[4] for l in lines) + 8
            h = len(lines) * d["size"] * 1.2 + 2
            x = d["x"] - 4 if d["align"] == "left" else (d["x"] - w + 4 if d["align"] == "right" else d["x"] - w / 2)
            c.new_path(); c.rectangle(x, d["y"], w, h); c.set_source_rgb(1, 1, 1); c.fill(); c.set_source_rgb(0, 0, 0)
        self._text(c, d["x"], d["y"], d["text"], d["size"], d["align"], d["bold"], d["italic"])

    def _arrow(self, c, d):
        pts = d["pts"]
        c.set_line_width(1.5)
        if d["dash"]:
            c.set_dash([8, 5])
        c.move_to(*pts[0])
        for p in pts[1:]:
            c.line_to(*p)
        c.stroke(); c.set_dash([])
        if d["head"] == "none":
            return
        (x0, y0), (x1, y1) = pts[-2], pts[-1]
        n = math.hypot(x1 - x0, y1 - y0); ux, uy = (x1 - x0) / n, (y1 - y0) / n
        L, W = (16, 8) if d["head"] == "hollow" else (13, 5.5)
        bx, by = x1 - ux * L, y1 - uy * L
        c.move_to(x1, y1); c.line_to(bx - uy * W, by + ux * W)
        if d["head"] == "open":
            c.move_to(x1, y1); c.line_to(bx + uy * W, by - ux * W); c.stroke()
        elif d["head"] == "hollow":
            c.line_to(bx + uy * W, by - ux * W); c.close_path()
            c.set_source_rgb(1, 1, 1); c.fill_preserve(); c.set_source_rgb(0, 0, 0); c.stroke()
        else:
            c.line_to(bx + uy * W, by - ux * W); c.close_path(); c.fill()

    def drawio(self, path, name):
        cells = []; n = [1]

        def nid():
            n[0] += 1; return "u%d" % n[0]
        tx = lambda s: html.escape(s.replace("\n", "<br>"))
        base = "fontFamily=Times New Roman;fontSize=16;html=1;whiteSpace=wrap;"
        for k, d in self.items:
            if k == "action":
                cells.append((d["x"], d["y"], d["w"], d["h"], "rounded=1;arcSize=25;" + base, tx(d["text"])))
            elif k == "box":
                cells.append((d["x"], d["y"], d["w"], d["h"], "rounded=0;" + base + ("fontStyle=1;" if d["bold"] else ""), tx(d["text"])))
            elif k == "diamond":
                s = d["s"]; cells.append((d["cx"] - s, d["cy"] - s, 2 * s, 2 * s, "rhombus;" + base, ""))
            elif k == "start":
                cells.append((d["cx"] - 14, d["cy"] - 14, 28, 28, "ellipse;fillColor=#000000;" + base, ""))
            elif k == "end":
                cells.append((d["cx"] - 16, d["cy"] - 16, 32, 32, "ellipse;shape=endState;fillColor=#000000;" + base, ""))
            elif k == "ellipse":
                cells.append((d["cx"] - d["w"] / 2, d["cy"] - d["h"] / 2, d["w"], d["h"], "ellipse;" + base, tx(d["text"])))
            elif k == "actor":
                cells.append((d["cx"] - 15, d["cy"] - 60, 30, 110, "shape=umlActor;verticalLabelPosition=bottom;verticalAlign=top;" + base, tx(d["text"])))
            elif k == "frame":
                if d["tag"]:
                    cells.append((d["x"], d["y"], d["w"], d["h"], "shape=umlFrame;width=70;height=28;align=left;spacingLeft=6;verticalAlign=top;" + base, tx(d["tag"] + "  " + (d["text"] or ""))))
                else:
                    cells.append((d["x"], d["y"], d["w"], d["h"], "rounded=0;fillColor=none;verticalAlign=top;fontStyle=1;" + base, tx(d["text"])))
            elif k == "rect":
                cells.append((d["x"], d["y"], d["w"], d["h"], "rounded=0;" + ("dashed=1;" if d["dash"] else "") + base, ""))
            elif k == "label":
                lines = d["text"].split("\n"); w = max(len(s) for s in lines) * 9 + 12; h = len(lines) * 21 + 4
                x = d["x"] if d["align"] == "left" else (d["x"] - w if d["align"] == "right" else d["x"] - w / 2)
                cells.append((x, d["y"], w, h, "text;align=%s;verticalAlign=top;%s" % (d["align"], base) + ("fontStyle=2;" if d["italic"] else ""), tx(d["text"])))
            elif k == "arrow":
                pts = d["pts"]
                end = {"filled": "block;endFill=1", "open": "open;endFill=0", "hollow": "block;endFill=0;endSize=14", "none": "none"}[d["head"]]
                mids = "".join('<mxPoint x="%.0f" y="%.0f"/>' % p for p in pts[1:-1])
                cells.append(("edge", end, d["dash"], pts[0], pts[-1], mids))
        out = []
        for cdef in cells:
            i = nid()
            if cdef[0] == "edge":
                _, end, dash, a, b, mids = cdef
                out.append('<mxCell id="%s" style="edgeStyle=none;rounded=0;html=1;endArrow=%s;%s" edge="1" parent="1"><mxGeometry relative="1" as="geometry"><mxPoint x="%.0f" y="%.0f" as="sourcePoint"/><mxPoint x="%.0f" y="%.0f" as="targetPoint"/><Array as="points">%s</Array></mxGeometry></mxCell>'
                           % (i, end, "dashed=1;" if dash else "", a[0], a[1], b[0], b[1], mids))
            else:
                x, y, w, h, st, val = cdef
                out.append('<mxCell id="%s" value="%s" style="%s" vertex="1" parent="1"><mxGeometry x="%.0f" y="%.0f" width="%.0f" height="%.0f" as="geometry"/></mxCell>' % (i, val, st, x, y, w, h))
        xml = '<mxfile host="drawio"><diagram name="%s" id="d"><mxGraphModel dx="%d" dy="%d" grid="1" gridSize="10" page="0"><root><mxCell id="0"/><mxCell id="1" parent="0"/>%s</root></mxGraphModel></diagram></mxfile>' % (html.escape(name), self.w, self.h, "".join(out))
        open(path, "w", encoding="utf-8").write(xml)
        import xml.dom.minidom; xml.dom.minidom.parse(path)
