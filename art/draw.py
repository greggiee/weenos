#!/usr/bin/env python3
"""Draws the Ween icons and pointers: draw.py OUT_DIR
OUT_DIR gets icons/Ween (icon theme), icons/Ween-* (pointer themes), logo.svg, logo.png"""
import json, math, os, subprocess, sys, tempfile
from concurrent.futures import ThreadPoolExecutor

OUT = sys.argv[1]


def write(path, text):
    path = os.path.join(OUT, path)
    os.makedirs(os.path.dirname(path), exist_ok=True)
    with open(path, "w") as f:
        f.write(text)


# ---------------------------------------------------------------- icons

# Superellipse, the shape of every icon
def squircle(c=64, r=56, n=4.6, steps=72):
    pts = []
    for i in range(steps):
        a = 2 * math.pi * i / steps
        x, y = math.cos(a), math.sin(a)
        pts.append(f"{c + r * math.copysign(abs(x) ** (2 / n), x):.2f} {c + r * math.copysign(abs(y) ** (2 / n), y):.2f}")
    return "M" + "L".join(pts) + "Z"


SHAPE = squircle()
INNER = squircle(r=54.6)
W_PATH = "M31 47C35 92 54 94 64 60C74 94 93 92 97 47"


def pane(a, b, c, glyph):
    """A pane of coloured glass with a white drawing in it."""
    return f'''<svg xmlns="http://www.w3.org/2000/svg" width="128" height="128" viewBox="0 0 128 128">
<defs>
<linearGradient id="g" x1="0.1" y1="0" x2="0.9" y2="1"><stop offset="0" stop-color="{a}"/><stop offset=".55" stop-color="{b}"/><stop offset="1" stop-color="{c}"/></linearGradient>
<linearGradient id="r" x1="0" y1="0" x2="1" y2="1"><stop offset="0" stop-color="#fff" stop-opacity=".95"/><stop offset=".35" stop-color="#fff" stop-opacity=".18"/><stop offset=".7" stop-color="#fff" stop-opacity=".12"/><stop offset="1" stop-color="#fff" stop-opacity=".7"/></linearGradient>
<linearGradient id="s" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#fff" stop-opacity=".5"/><stop offset="1" stop-color="#fff" stop-opacity="0"/></linearGradient>
<linearGradient id="w" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#fff"/><stop offset="1" stop-color="#fff" stop-opacity=".78"/></linearGradient>
<radialGradient id="l" cx=".5" cy="1.05" r=".75"><stop offset="0" stop-color="#fff" stop-opacity=".38"/><stop offset="1" stop-color="#fff" stop-opacity="0"/></radialGradient>
<clipPath id="k"><path d="{SHAPE}"/></clipPath>
</defs>
<path d="{SHAPE}" transform="translate(0 3)" fill="#000" opacity=".16"/>
<path d="{SHAPE}" fill="url(#g)"/>
<path d="{SHAPE}" fill="url(#l)"/>
<path clip-path="url(#k)" d="M0 0H128V44C96 62 40 34 0 62Z" fill="url(#s)" opacity=".55"/>
<g transform="translate(0 2.5)" opacity=".2">{glyph.replace("url(#w)", "#000").replace("#fff", "#000")}</g>
{glyph}
<path d="{INNER}" fill="none" stroke="url(#r)" stroke-width="2.6"/>
</svg>
'''


def line(d, width=8, color="url(#w)", extra=""):
    return f'<path d="{d}" fill="none" stroke="{color}" stroke-width="{width}" stroke-linecap="round" stroke-linejoin="round" {extra}/>'


def solid(d, extra=""):
    return f'<path d="{d}" fill="url(#w)" stroke="url(#w)" stroke-width="4" stroke-linejoin="round" {extra}/>'


def dot(x, y, r, extra=""):
    return f'<circle cx="{x}" cy="{y}" r="{r}" fill="url(#w)" {extra}/>'


def box(x, y, w, h, r, extra=""):
    return f'<rect x="{x}" y="{y}" width="{w}" height="{h}" rx="{r}" fill="url(#w)" {extra}/>'


# a horizontal straight line has no height for a gradient: drawn in plain white
def bar(x1, x2, y, width=8, extra=""):
    return line(f"M{x1} {y}H{x2}", width, "#fff", extra)


LOGO = pane("#7c5cff", "#3f6be8", "#35e0d0", line(W_PATH, 13))
DOWN = line("M64 40V80M46 64L64 82L82 64", 9)
APPS = {
    "org.weenos.Center": LOGO,
    # the start button: only the letter, in the colours of the logo, so that it sits in the bar like a jewel
    "org.weenos.Start": pane("#8f74ff", "#4b7bf5", "#35e0d0", line(W_PATH, 15)),
    "org.weenos.Studio": pane("#a06bff", "#5b36d6", "#1c1a52",
        '<circle cx="64" cy="64" r="29" fill="#fff" fill-opacity=".14" stroke="url(#w)" stroke-width="8"/>' + '<circle cx="64" cy="64" r="15" fill="#ff4f6d"/>'),
    "com.system76.CosmicStore": pane("#ff7ac0", "#c052ef", "#5b5bf6",
        solid("M38 50H90L95 92Q95 97 90 97H38Q33 97 33 92Z") + line("M50 58V46A14 14 0 0 1 78 46V58", 7)
        + line("M64 64V84M55 76L64 85L73 76", 6, "#a23fe0")),
    "com.system76.CosmicTerm": pane("#46506e", "#1d2338", "#0b0e1a",
        line("M36 44L56 64L36 84", 10, "#5ff2dc") + bar(66, 92, 85, 10)),
    "com.system76.CosmicSettings": pane("#aab6cb", "#6d7c98", "#434e68",
        "".join(bar(36, 92, y, 7, 'opacity=".55"') + dot(x, y, 9.5) for x, y in ((78, 44), (50, 64), (70, 84)))),
    "com.system76.CosmicFiles": pane("#74c9ff", "#2f95f5", "#2362e2",
        solid("M32 46Q32 39 39 39H54L62 47H89Q96 47 96 54V60H32Z", 'opacity=".72"')
        + solid("M32 57H96V84Q96 91 89 91H39Q32 91 32 84Z")),
    "com.system76.CosmicEdit": pane("#ffd56a", "#ff9f43", "#f4693d",
        box(36, 33, 48, 62, 8, 'opacity=".8"') + "".join(line(f"M46 {y}H{x}", 5, "#ee7a3c") for x, y in ((74, 49), (74, 62), (62, 75)))
        + line("M66 86L94 54", 11) + line("M62 91L66 86", 5)),
    "com.system76.CosmicAppLibrary": pane("#6f7cff", "#7e4df0", "#d14fd8",
        "".join(box(x, y, 15, 15, 5) for x in (34, 56.5, 79) for y in (34, 56.5, 79))),
    "com.system76.CosmicLauncher": pane("#5ff0c8", "#22b8c9", "#2279d9",
        '<circle cx="58" cy="58" r="20" fill="#fff" fill-opacity=".22" stroke="url(#w)" stroke-width="9"/>' + line("M74 74L92 92", 11)),
    "com.system76.CosmicWorkspaces": pane("#8fe3ff", "#5a9bf5", "#6a5cf0",
        box(32, 38, 46, 34, 8, 'opacity=".55"') + box(50, 56, 46, 34, 8)),
    "com.system76.CosmicPlayer": pane("#ff9a76", "#f7486b", "#a82bd0", line("M52 42L88 64L52 86Z", 9) + solid("M52 42L88 64L52 86Z")),
    "com.system76.CosmicScreenshot": pane("#9affc0", "#34c98a", "#168a8c",
        line("M36 50V42Q36 36 42 36H50M78 36H86Q92 36 92 42V50M92 78V86Q92 92 86 92H78M50 92H42Q36 92 36 86V78", 7) + dot(64, 64, 14)),
    "org.gnome.DiskUtility": pane("#c4cede", "#8795ae", "#556480",
        '<circle cx="64" cy="64" r="27" fill="#fff" fill-opacity=".25" stroke="url(#w)" stroke-width="8"/>' + dot(64, 64, 8)),
    "org.gnome.FileRoller": pane("#e9c08c", "#c98a52", "#96562f",
        box(34, 38, 60, 16, 5) + box(38, 58, 52, 36, 6, 'opacity=".85"') + bar(56, 72, 68, 6, 'style="stroke:#a8673b"')),
    "org.fedoraproject.AnacondaInstaller": pane("#35e0d0", "#3f8be8", "#7c5cff",
        line("M64 32V70M48 56L64 72L80 56", 9) + box(34, 80, 60, 16, 7, 'opacity=".85"')),
    "com.system76.CosmicInitialSetup": LOGO,
    "epic-games": pane("#5a5a66", "#2c2c34", "#101014",
        solid("M46 46H82Q96 46 98 74Q99 86 90 86Q84 86 78 76H50Q44 86 38 86Q29 86 30 74Q32 46 46 46Z") + line("M50 55V69M43 62H57", 6, "#22222a")
        + '<circle cx="76" cy="58" r="4" fill="#22222a"/><circle cx="83" cy="66" r="4" fill="#22222a"/>'),
}


def folder(a, b, glyph=""):
    return f'''<svg xmlns="http://www.w3.org/2000/svg" width="128" height="128" viewBox="0 0 128 128">
<defs><linearGradient id="g" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="{a}"/><stop offset="1" stop-color="{b}"/></linearGradient>
<linearGradient id="r" x1="0" y1="0" x2="1" y2="1"><stop offset="0" stop-color="#fff" stop-opacity=".95"/><stop offset=".5" stop-color="#fff" stop-opacity=".2"/><stop offset="1" stop-color="#fff" stop-opacity=".6"/></linearGradient>
<linearGradient id="w" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#fff"/><stop offset="1" stop-color="#fff" stop-opacity=".8"/></linearGradient></defs>
<path d="M12 34Q12 22 24 22H46Q51 22 54 25L60 31H104Q116 31 116 43V96Q116 108 104 108H24Q12 108 12 96Z" fill="{b}"/>
<path d="M20 40H108V80H20Z" fill="#fff" opacity=".35"/>
<path d="M12 58Q12 46 24 46H104Q116 46 116 58V96Q116 108 104 108H24Q12 108 12 96Z" fill="url(#g)"/>
<path d="M13.2 58Q13.2 47.2 24 47.2H104Q114.800 47.2 114.8 58V96Q114.8 106.8 104 106.8H24Q13.2 106.8 13.2 96Z" fill="none" stroke="url(#r)" stroke-width="2.4"/>
<g transform="translate(26 40) scale(.6)">{glyph}</g>
</svg>
'''


BLUE = ("#8fd4ff", "#3b8df2")
PLACES = {
    "folder": folder(*BLUE),
    "user-home": folder(*BLUE, line("M36 64L64 38L92 64M46 60V90H82V60", 9)),
    "folder-documents": folder(*BLUE, line("M42 44H86M42 62H86M42 80H70", 9, "#fff")),
    "folder-download": folder("#8ff0d8", "#22b1a8", DOWN),
    "folder-music": folder("#ffb0d4", "#ee4f93", line("M52 84V44L86 38V78", 8) + dot(44, 84, 10) + dot(78, 78, 10)),
    "folder-pictures": folder("#d0b8ff", "#8a5cf2", line("M34 86L54 60L68 76L78 66L94 86Z", 8) + dot(80, 46, 8)),
    "folder-videos": folder("#ffc49a", "#f2703f", solid("M52 42L88 64L52 86Z")),
    "folder-publicshare": folder(*BLUE, dot(50, 54, 10) + dot(78, 54, 10) + line("M34 86Q50 66 64 80Q78 66 94 86", 8)),
    "folder-templates": folder(*BLUE, line("M42 40H72L86 54V88H42Z", 8)),
    "folder-games": folder("#a7a2ff", "#5a4fe8", line("M44 52V76M32 64H56", 9) + dot(78, 56, 7) + dot(90, 72, 7)),
    "user-desktop": folder("#a5b6d8", "#5f76a8", box(36, 42, 56, 38, 7) + line("M52 90H76", 8, "#fff")),
}
INDEX = """[Icon Theme]
Name=Ween
Comment=Liquid glass icons of Ween OS
Inherits=Cosmic,Pop,Adwaita,hicolor
Example=folder
Directories=scalable/apps,scalable/places

[scalable/apps]
Size=128
MinSize=16
MaxSize=512
Type=Scalable
Context=Applications

[scalable/places]
Size=128
MinSize=16
MaxSize=512
Type=Scalable
Context=Places
"""

# ---------------------------------------------------------------- pointers

# every theme: fill from, fill to, edge, outline, accent
POINTERS = {
    "Ween-Glass": ("#ffffff", "#b9d8ff", "#ffffff", "#17305c", "#3f8cff"),
    "Ween-Night": ("#3b4260", "#0d1020", "#dfe8ff", "#05070f", "#8fb4ff"),
    "Ween-Aurora": ("#8a6bff", "#27dcc9", "#ffffff", "#1b1650", "#ff6fc3"),
}
ARROW = "M7 4.500L7 24.2L12.1 19.7L15.400 27.200L19 25.600L15.700 18.200L22.300 17.700Z"


def pointer(theme, parts, extra="", box=32):
    """parts: (path, width, closed). Outline, edge and glass are the same path, thinner and thinner."""
    a, b, edge, outline, accent = theme
    def layer(color, more, opacity=1.0, move=""):
        out = ""
        for d, width, closed in parts:
            fill = color if closed else "none"
            out += f'<path d="{d}" fill="{fill}" stroke="{color}" stroke-width="{width + more:.2f}"/>'
        return f'<g opacity="{opacity}" {move}>{out}</g>'
    return f'''<svg xmlns="http://www.w3.org/2000/svg" width="{box}" height="{box}" viewBox="0 0 {box} {box}">
<defs><linearGradient id="f" gradientUnits="userSpaceOnUse" x1="7" y1="4" x2="20" y2="28"><stop offset="0" stop-color="{a}"/><stop offset="1" stop-color="{b}"/></linearGradient></defs>
<g stroke-linecap="round" stroke-linejoin="round">
{layer("#000", 3.2, .10, 'transform="translate(.5 1.3)"')}{layer("#000", 2.2, .14, 'transform="translate(.4 .9)"')}
{layer(outline, 2.0, .85)}{layer(edge, 0.9)}{layer("url(#f)", -0.7)}
</g>{extra}
</svg>
'''


def ring(theme, x, y, r, width, frame, frames):
    """Two drops chasing each other around."""
    a, b, edge, outline, accent = theme
    turn = 360 * frame / frames
    size = 2 * math.pi * r
    long = size * (0.30 + 0.16 * math.sin(2 * math.pi * frame / frames))
    out = f'<circle cx="{x}" cy="{y}" r="{r}" fill="{outline}" fill-opacity=".14" stroke="{outline}" stroke-opacity=".8" stroke-width="{width + 1.6}"/>'
    out += f'<circle cx="{x}" cy="{y}" r="{r}" fill="none" stroke="{edge}" stroke-opacity=".9" stroke-width="{width}"/>'
    for add, color in ((0, accent), (180, b if b != "#0d1020" else "#7a86c8")):
        out += (f'<circle cx="{x}" cy="{y}" r="{r}" fill="none" stroke="{color}" stroke-width="{width}" stroke-linecap="round" '
                f'stroke-dasharray="{long:.2f} {size - long:.2f}" transform="rotate({turn + add:.1f} {x} {y})"/>')
    return out


def badge(theme, d, color=None):
    outline = theme[3]
    return (f'<circle cx="24" cy="24" r="6.2" fill="{color or theme[4]}" stroke="#fff" stroke-width="1.2"/>'
            f'<path d="{d}" fill="none" stroke="#fff" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round"/>')


FINGERS = [("M12.500 6.500V18", 3.4, False), ("M16.300 13.800V18", 3.4, False), ("M19.900 14.800V18", 3.4, False), ("M23.400 16.300V19", 3.2, False),
           ("M8 18.500L12 23", 3.4, False), ("M12.500 17.500H23.400V21Q23.400 26.500 18.800 26.500H16.600Q13.800 26.500 12.500 24Z", 3.0, True)]
FIST = [("M11.500 14.500V18", 3.4, False), ("M15.300 13.300V18", 3.4, False), ("M19.100 13.600V18", 3.4, False), ("M22.700 15.200V19", 3.2, False),
        ("M8.800 19L12 22", 3.4, False), ("M11.500 17.500H22.700V21Q22.700 26 18.300 26H16Q13 26 11.500 23.600Z", 3.0, True)]
PALM = [("M11.800 10.500V18", 3.4, False), ("M15.500 8.500V18", 3.4, False), ("M19.200 9.500V18", 3.4, False), ("M22.800 12.500V19", 3.2, False),
        ("M7.800 17.500L12 22.500", 3.4, False), ("M11.800 17.500H22.800V21Q22.800 26.500 18.300 26.500H16Q13 26.500 11.800 24Z", 3.0, True)]


def arrows(angles, reach=11, bar=True):
    """Arrow heads pointing away from the middle, joined by a bar."""
    parts = []
    for deg in angles:
        t = math.radians(deg)
        c, s = math.cos(t), math.sin(t)
        at = lambda u, v: f"{16 + u * c - v * s:.2f} {16 + u * s + v * c:.2f}"
        parts.append((f"M{at(reach, 0)}L{at(reach - 4.6, 4)}L{at(reach - 4.6, -4)}Z", 1.4, True))
        if bar:
            parts.append((f"M16 16L{at(reach - 4, 0)}", 2.2, False))
    return parts


def split(horizontal):
    parts = arrows((0, 180) if horizontal else (90, 270), 12, False)
    gap = "M14.3 8V24M17.7 8V24" if horizontal else "M8 14.300H24M8 17.700H24"
    return parts + [(gap, 1.2, False)]


def shapes(theme):
    """name -> (list of frames, hotspot x, hotspot y, other names)"""
    glass = "M11 11A6.500 6.500 0 1 1 10.900 11.100Z"
    lens = [("M13.500 6.500A7 7 0 1 1 13.400 6.500Z", 1.6, True), ("M19 19L25 25", 3.2, False)]
    arrow = [(ARROW, 1.6, True)]
    one = lambda parts, extra="": [pointer(theme, parts, extra)]
    ink = theme[3] if theme[0] == "#ffffff" else "#fff"
    sign = lambda d: f'<path d="{d}" fill="none" stroke="{ink}" stroke-width="1.8" stroke-linecap="round"/>'
    return {
        "default": (one(arrow), 7, 4.5, "left_ptr arrow top_left_arrow size-bdiag-dummy"),
        "pointer": (one(FINGERS), 12.5, 5, "hand1 hand2 pointing_hand openhand-dummy"),
        "grab": (one(PALM), 15.5, 16, "openhand hand"),
        "grabbing": (one(FIST), 15.5, 16, "closedhand dnd-none dnd-move fleur-dummy"),
        "text": (one([("M12 6Q16 6 16 9.500V22.500Q16 26 12 26M20 6Q16 6 16 9.500M16 22.500Q16 26 20 26", 1.5, False)]), 16, 16, "xterm ibeam"),
        "vertical-text": (one([("M6 12Q6 16 9.500 16H22.500Q26 16 26 12M6 20Q6 16 9.500 16M22.500 16Q26 16 26 20", 1.5, False)]), 16, 16, ""),
        "wait": ([pointer(theme, [], ring(theme, 16, 16, 8.5, 4, i, 24)) for i in range(24)], 16, 16, "watch"),
        "progress": ([pointer(theme, arrow, ring(theme, 24.5, 9, 4.2, 2.6, i, 24)) for i in range(24)], 7, 4.5, "left_ptr_watch half-busy"),
        "crosshair": (one([("M16 5V12.500M16 19.500V27M5 16H12.500M19.500 16H27", 1.4, False)], f'<circle cx="16" cy="16" r="1.4" fill="{theme[4]}"/>'), 16, 16, "cross tcross diamond_cross"),
        "cell": (one([("M16 7V25M7 16H25", 3.4, False)]), 16, 16, "plus"),
        "move": (one(arrows((0, 90, 180, 270), 12)), 16, 16, "all-scroll fleur size_all"),
        "ew-resize": (one(arrows((0, 180), 12)), 16, 16, "e-resize w-resize sb_h_double_arrow h_double_arrow size_hor left_side right_side"),
        "ns-resize": (one(arrows((90, 270), 12)), 16, 16, "n-resize s-resize sb_v_double_arrow v_double_arrow size_ver top_side bottom_side"),
        "nwse-resize": (one(arrows((45, 225), 12)), 16, 16, "nw-resize se-resize bd_double_arrow size_fdiag top_left_corner bottom_right_corner"),
        "nesw-resize": (one(arrows((135, 315), 12)), 16, 16, "ne-resize sw-resize fd_double_arrow size_bdiag top_right_corner bottom_left_corner"),
        "col-resize": (one(split(True)), 16, 16, "split_h"),
        "row-resize": (one(split(False)), 16, 16, "split_v"),
        "not-allowed": (one([], f'<circle cx="16" cy="16" r="9" fill="none" stroke="{theme[3]}" stroke-width="6"/><path d="M10 10L22 22" stroke="{theme[3]}" stroke-width="6"/>'
            '<circle cx="16" cy="16" r="9" fill="none" stroke="#fff" stroke-width="4.4"/><path d="M10 10L22 22" stroke="#fff" stroke-width="4.4"/>'
            '<circle cx="16" cy="16" r="9" fill="none" stroke="#ff4d67" stroke-width="3"/><path d="M10 10L22 22" stroke="#ff4d67" stroke-width="3"/>'), 16, 16, "no-drop forbidden crossed_circle dnd-no-drop circle"),
        "help": (one(arrow, badge(theme, "M22.300 22.400Q22.300 20.700 24 20.700Q25.700 20.700 25.700 22.300Q25.700 23.400 24 24.200V24.800M24 27V27.100")), 7, 4.5, "question_arrow whats_this left_ptr_help"),
        "copy": (one(arrow, badge(theme, "M24 21V27M21 24H27", "#22b573")), 7, 4.5, "dnd-copy"),
        "alias": (one(arrow, badge(theme, "M21.500 26.500L26.300 21.700M22.700 21.500H26.500V25.300")), 7, 4.5, "link dnd-link"),
        "context-menu": (one(arrow, badge(theme, "M21.500 22H26.500M21.500 24H26.500M21.500 26H26.500")), 7, 4.5, ""),
        "zoom-in": (one(lens, sign("M13.500 10.500V16.500M10.500 13.500H16.500")), 13.5, 13.5, ""),
        "zoom-out": (one(lens, sign("M10.500 13.500H16.500")), 13.5, 13.5, ""),
        "color-picker": (one([("M8 24L18 14M15 11L21 17M19 13L23 9", 3.0, False)]), 6.5, 25.5, "dropper"),
        "pencil": (one([("M8 24L10 18.500L22 6.500L25.500 10L13.500 22Z", 1.4, True)]), 7.5, 24.5, "draft"),
    }


NOMINAL = 24  # the arrow is about this tall in the 32 px picture
SIZES = (24, 28, 32, 40, 48, 64, 96)


def pointer_theme(name, theme, pool):
    base = f"icons/{name}"
    write(f"{base}/index.theme", f"[Icon Theme]\nName={name.replace('-', ' ')}\nInherits=Adwaita\n")
    write(f"{base}/cursor.theme", f"[Icon Theme]\nName={name.replace('-', ' ')}\nInherits=Adwaita\n")
    jobs = []
    for shape, (frames, x, y, also) in shapes(theme).items():
        meta = []
        with_delay = len(frames) > 1
        for i, svg in enumerate(frames):
            file = f"{shape}{f'-{i:02}' if with_delay else ''}.svg"
            write(f"{base}/cursors_scalable/{shape}/{file}", svg)
            entry = {"filename": file, "hotspot_x": x, "hotspot_y": y, "nominal_size": NOMINAL}
            if with_delay:
                entry["delay"] = 40
            meta.append(entry)
        write(f"{base}/cursors_scalable/{shape}/metadata.json", json.dumps(meta))
        os.makedirs(f"{OUT}/{base}/cursors", exist_ok=True)
        for other in also.split():
            if other.endswith("-dummy"):
                continue
            for kind in ("cursors", "cursors_scalable"):
                link = f"{OUT}/{base}/{kind}/{other}"
                if not os.path.lexists(link):
                    os.symlink(shape, link)
        jobs.append(pool.submit(bitmaps, base, shape, len(frames), x, y))
    write(f"cursors/{name}.svg", shapes(theme)["default"][0][0])
    return jobs


def bitmaps(base, shape, frames, x, y):
    with tempfile.TemporaryDirectory() as tmp:
        config = []
        for size in SIZES:
            scale = size / NOMINAL
            px = round(32 * scale)
            for i in range(frames):
                file = f"{shape}{f'-{i:02}' if frames > 1 else ''}"
                png = f"{tmp}/{size}-{i}.png"
                subprocess.run(["rsvg-convert", "-w", str(px), "-h", str(px), "-o", png,
                                f"{OUT}/{base}/cursors_scalable/{shape}/{file}.svg"], check=True)
                config.append(f"{size} {int(x * scale)} {int(y * scale)} {png}" + (" 40" if frames > 1 else ""))
        subprocess.run(["xcursorgen", "-", f"{OUT}/{base}/cursors/{shape}"], input="\n".join(config) + "\n", text=True, check=True)


write("cursors/Adwaita.svg", pointer(("#000", "#000", "#fff", "#fff", "#000"), [(ARROW, 1.0, True)]))
write("icons/Ween/index.theme", INDEX)
for name, svg in APPS.items():
    write(f"icons/Ween/scalable/apps/{name}.svg", svg)
for name, svg in PLACES.items():
    write(f"icons/Ween/scalable/places/{name}.svg", svg)
write("logo.svg", LOGO)
subprocess.run(["rsvg-convert", "-w", "512", "-o", f"{OUT}/logo.png", f"{OUT}/logo.svg"], check=True)
# the ring of the start-up screen
os.makedirs(f"{OUT}/plymouth", exist_ok=True)
subprocess.run(["rsvg-convert", "-w", "220", "-o", f"{OUT}/plymouth/watermark.png", f"{OUT}/logo.svg"], check=True)
for i in range(36):
    svg = pointer(POINTERS["Ween-Aurora"], [], ring(POINTERS["Ween-Aurora"], 16, 16, 9, 2.6, i, 36))
    subprocess.run(["rsvg-convert", "-w", "88", "-o", f"{OUT}/plymouth/throbber-{i + 1:04}.png"], input=svg, text=True, check=True)
with ThreadPoolExecutor(os.cpu_count()) as pool:
    for name, theme in POINTERS.items():
        for job in pointer_theme(name, theme, pool):
            job.result()
