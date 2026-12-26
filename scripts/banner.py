#!/usr/bin/env python3
"""Draws the banner of the README: the word specbar, with the bar as the stem of its b.

    scripts/banner.py FONT.ttf docs/images/banner.svg

The letters are strokes; the small text is turned into outlines of FONT, so that the image needs no
font. The committed one was drawn with Ubuntu. Needs fontTools.
"""

import sys
from fontTools.ttLib import TTFont
from fontTools.pens.svgPathPen import SVGPathPen
from fontTools.pens.transformPen import TransformPen
FONT, OUT = sys.argv[1:3]
font = TTFont(FONT)
if "fvar" in font:
    from fontTools.varLib.instancer import instantiateVariableFont
    axes = {a.axisTag: a.defaultValue for a in font["fvar"].axes}
    axes["wght"] = 500
    font = instantiateVariableFont(font, axes)
glyphs, cmap, upm = font.getGlyphSet(), font.getBestCmap(), font["head"].unitsPerEm
def text(s, x, y, size, fill, anchor="start", track=0):
    k = size / upm
    width = sum(glyphs[cmap[ord(c)]].width * k + track for c in s) - track
    if anchor == "middle": x -= width / 2
    out = []
    for c in s:
        g = glyphs[cmap[ord(c)]]; pen = SVGPathPen(glyphs, lambda v: f"{v:.1f}".rstrip("0").rstrip("."))
        g.draw(TransformPen(pen, (k, 0, 0, -k, x, y))); out.append(pen.getCommands()); x += g.width * k + track
    return f'<path fill="{fill}" d="{"".join(out)}"/>'
# Catppuccin Frappé
C = dict(text="#c6d0f5", sub="#a5adce", mauve="#ca9ee6", base="#303446", mantle="#292c3c", crust="#232634", s0="#414559", s1="#51576d", s2="#626880",
         green="#a6d189", peach="#ef9f76", blue="#8caaee", yellow="#e5c890", red="#e78284", teal="#81c8be")
W, H = 1280, 420
T = 28           # stroke of the letters
R = 53           # radius of the bowls, to the middle of the stroke
CY = 196         # middle of the x-height
top, base = CY - R - T / 2, CY + R + T / 2
o = []
a = o.append
a(f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {W} {H}" role="img" aria-label="specbar">')
a(f'<clipPath id="card"><rect width="{W}" height="{H}" rx="18"/></clipPath><g clip-path="url(#card)">')
a(f'<rect width="{W}" height="{H}" fill="{C["mantle"]}"/>')
letters = []
def L(d, color="text"): letters.append(f'<path d="{d}" fill="none" stroke="{C[color]}" stroke-width="{T}"/>')
gap = 30
x = 120
# s: flat ends, as those of the r
r = R / 2; w = 38
lx = x + T / 2 + r
L(f"M{lx+w+r+6:.1f} {CY-R}H{lx:.1f}A{r} {r} 0 0 0 {lx:.1f} {CY}H{lx+w:.1f}A{r} {r} 0 0 1 {lx+w:.1f} {CY+R}H{lx-r-6:.1f}")
x = lx + w + r + T / 2 + gap - 4
def ring(cx, color="text"): letters.append(f'<circle cx="{cx:.1f}" cy="{CY}" r="{R}" fill="none" stroke="{C[color]}" stroke-width="{T}"/>')
# p
cx = x + T / 2 + R; ring(cx); L(f"M{cx-R:.1f} {top}V{base+72}"); x = cx + R + T / 2 + gap - 4
# e
cx = x + T / 2 + R; k = R * 0.80; kk = R * 0.60
L(f"M{cx-R:.1f} {CY}H{cx+R:.1f}A{R} {R} 0 1 0 {cx+k*0.86:.1f} {CY+(R**2-(k*0.86)**2)**.5:.1f}"); x = cx + R + T / 2 + gap - 6
# c
cx = x + T / 2 + R
L(f"M{cx+k*0.86:.1f} {CY-(R**2-(k*0.86)**2)**.5:.1f}A{R} {R} 0 1 0 {cx+k*0.86:.1f} {CY+(R**2-(k*0.86)**2)**.5:.1f}"); x = cx + R + gap - 6
# the bar is the stem of the b
BW = 64; bx = round(x); P = 6
bar = []
b = bar.append
b(f'<rect x="{bx}" y="-2" width="{BW}" height="{H+4}" fill="{C["crust"]}" stroke="{C["s0"]}" stroke-width="1.5"/>')
def box(y0, y1, fill="base", line="s1"):
    b(f'<rect x="{bx+P}" y="{y0}" width="{BW-2*P}" height="{y1-y0}" rx="3" fill="{C[fill]}" stroke="{C[line]}" stroke-width="1.5"/>')
mid = bx + BW / 2
box(6, 54)       # workspaces
for i in range(4):
    gx, gy = mid - 17 + (i % 2) * 18, 13 + (i // 2) * 18
    b(f'<rect x="{gx}" y="{gy}" width="16" height="16" rx="2" fill="{C["mauve"] if i == 0 else C["s0"]}"/>')
stem0 = 60
b(f'<rect x="{bx+P}" y="{stem0}" width="{BW-2*P}" height="{base-stem0}" rx="3" fill="{C["mauve"]}"/>')
# tasks in the focused box, the stem
for i, (kind, col) in enumerate((("c", "crust"), ("s", "crust"), ("d", "crust"))):
    y = 84 + i * 32
    f = f'fill="{C[col]}"'
    if kind == "c": b(f'<circle cx="{mid}" cy="{y}" r="9.5" {f}/>')
    if kind == "s": b(f'<rect x="{mid-9}" y="{y-9}" width="18" height="18" rx="4" {f}/>')
    if kind == "d": b(f'<path d="M{mid} {y-11}L{mid+11} {y}L{mid} {y+11}L{mid-11} {y}Z" {f}/>')
y = base + 6
box(y, y + 32)  # battery
# On its side and in one colour, as specbar draws it in a bar 42 thick (36 by 18 pixels, here
# 1.3 times that): the case, the cap on the right, and the filling at 72 %.
b(f'<path transform="translate({mid-23.4:.1f} {y+16-11.7:.1f}) scale(1.3)" fill="{C["green"]}" d="M0 0h33v18H0zM2 2v14h29V2zM33 5h3v8h-3zM3 3h19v12H3z"/>')
y += 38
box(y, H - 6)   # clock
m = (y + H - 6) / 2
b(text("09", mid, m - 4, 27, C["text"], "middle")); b(text("41", mid, m + 24, 27, C["text"], "middle"))
# bowl of the b
cx = bx + BW - P + R - 8
letters.append(f'<path d="M{bx+BW-P-2} {CY-R}H{cx}A{R} {R} 0 0 1 {cx} {CY+R}H{bx+BW-P-2}" fill="none" stroke="{C["mauve"]}" stroke-width="{T}"/>')
x = cx + R + T / 2 + gap - 6
# a
cx = x + T / 2 + R; ring(cx); L(f"M{cx+R:.1f} {top}V{base}"); x = cx + R + T / 2 + gap
# r
L(f"M{x+T/2:.1f} {top}V{base}M{x+T/2:.1f} {CY}A{R} {R} 0 0 1 {x+T/2+R:.1f} {CY-R}H{x+T/2+R+8:.1f}")
end = x + T / 2 + R + 8
o += bar[:1] + letters + bar[1:]
a(text("A status bar for Wayland,", bx + BW + 34, base + 62, 27, C["text"]))
a(text("in the spirit of tint2.", bx + BW + 34, base + 97, 27, C["sub"]))
a("</g></svg>")
open(OUT, "w").write("\n".join(o) + "\n"); print("letters end", end, "bar", bx, "base", base)
