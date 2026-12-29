#!/usr/bin/env python3
"""Generate Click & Play's original, compact icon font (dev-only: pip install fonttools)."""
from pathlib import Path
from math import cos, sin, tau, pi

from fontTools.fontBuilder import FontBuilder
from fontTools.pens.ttGlyphPen import TTGlyphPen
from fontTools.ttLib import TTFont

OUTPUT = Path(__file__).resolve().parents[1] / "crates/desktop/assets/click-play-icons.ttf"
glyphs = {}
mapping = {}
metrics = {}

def polygon(pen, points):
    points = [(round(x), round(y)) for x, y in points]
    pen.moveTo(points[0])
    for point in points[1:]:
        pen.lineTo(point)
    pen.closePath()

def ring(cx, cy, r, steps=32, reverse=False):
    points = [(cx + r * cos(i * tau / steps), cy + r * sin(i * tau / steps)) for i in range(steps)]
    return points[::-1] if reverse else points

def fill(name, code, contours):
    pen = TTGlyphPen(None)
    for outline in contours:
        polygon(pen, outline)
    glyphs[name] = pen.glyph()
    metrics[name] = (1000, round(min(x for outline in contours for x, _ in outline)))
    mapping[code] = name

def ccw(points):
    if sum(x * b - a * y for (x, y), (a, b) in zip(points, points[1:] + points[:1])) < 0:
        return points[::-1]
    return points

# Solid silhouettes and thick outlines, deliberately readable at 14–19 px.
fill("pencil", 0xE000, [
    ccw([(130,115),(168,345),(676,853),(838,691),(330,183)]),
    ccw([(730,906),(783,959),(944,798),(891,745)]),
])
folder = ccw([(75,195),(75,750),(380,750),(472,640),(925,640),(925,195)])
hole = ccw([(178,298),(178,647),(340,647),(428,537),(822,537),(822,298)])
fill("folder", 0xE001, [folder, hole[::-1]])
gear = []
for i in range(8):
    for offset, radius in [(-0.42,315),(-0.25,315),(-0.20,420),(0.20,420),(0.25,315),(0.42,315)]:
        angle = (i + offset) * tau / 8
        gear.append((500 + radius*cos(angle), 450 + radius*sin(angle)))
fill("settings", 0xE002, [gear, ring(500,450,150,reverse=True)])
left = ccw([(650,835),(739,746),(443,450),(739,154),(650,65),(265,450)])
fill("left", 0xE003, [left])
fill("right", 0xE004, [ccw([(1000-x,y) for x,y in left])])
# Counterclockwise arc, with an arrowhead at its upper right.
angles = [pi/4 + i * (tau - pi/2) / 40 for i in range(41)]
outer = [(500+350*cos(a),450+350*sin(a)) for a in angles]
inner = [(500+239*cos(a),450+239*sin(a)) for a in reversed(angles)]
fill("refresh", 0xE005, [ccw(outer+inner), ccw([(748,870),(748,485),(420,698)])])
fill("selected", 0xE006, [ring(500,450,275)])
fill("unselected", 0xE007, [ring(500,450,275),ring(500,450,175,reverse=True)])
fill("minus", 0xE008, [[(192,390),(808,390),(808,510),(192,510)]])
fill("plus", 0xE009, [
    ccw([(192,390),(440,390),(440,142),(560,142),(560,390),(808,390),(808,510),
         (560,510),(560,758),(440,758),(440,510),(192,510)])
])
fill("account", 0xE00A, [
    ring(500,670,178),
    ccw([(145,180),(145,280),(190,365),(310,418),(690,418),(810,365),(855,280),(855,180)])
])
glyphs[".notdef"] = TTGlyphPen(None).glyph()
metrics[".notdef"] = (1000, 0)
font = FontBuilder(1000, isTTF=True)
font.setupGlyphOrder([".notdef"] + list(mapping.values()))
font.setupCharacterMap(mapping)
font.setupGlyf(glyphs)
font.setupHorizontalMetrics(metrics)
font.setupHorizontalHeader(ascent=1000, descent=0)
font.setupNameTable({"familyName":"Click Play Icons","styleName":"Regular","uniqueFontIdentifier":"Masato Click Play Icons 1.0",
    "fullName":"Click Play Icons Regular","psName":"ClickPlayIcons-Regular","version":"Version 1.0",
    "copyright":"Copyright (c) 2026 Masato. MIT license."})
font.setupOS2(sTypoAscender=1000,sTypoDescender=0,sTypoLineGap=0,usWinAscent=1000,usWinDescent=0)
font.setupPost()
font.setupMaxp()
font.font.recalcTimestamp = False
font.font["head"].created = font.font["head"].modified = 3860438400
font.save(OUTPUT)
with TTFont(OUTPUT) as check:
    assert check.getBestCmap() == mapping
    for glyph in mapping.values():
        assert check["glyf"][glyph].numberOfContours > 0
print(f"{OUTPUT.name}: {len(mapping)} original glyphs, {OUTPUT.stat().st_size} bytes")
