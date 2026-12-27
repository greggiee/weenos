#!/bin/bash
# Rasterise the artwork at 2x at build time. The initramfs needs only five
# small images and moves just one sprite on a normal refresh.
set -euo pipefail
out=$1/plymouth
mkdir -p "$out"
rsvg-convert -w 256 -o "$out/mark.png" "$1/logo.svg"
rsvg-convert -o "$out/light.png" <<'SVG'
<svg xmlns="http://www.w3.org/2000/svg" width="720" height="480" viewBox="0 0 720 480">
<defs>
 <radialGradient id="l"><stop stop-color="#6641dc" stop-opacity=".30"/><stop offset="1" stop-color="#422cb0" stop-opacity="0"/></radialGradient>
 <radialGradient id="r"><stop stop-color="#2089e6" stop-opacity=".23"/><stop offset="1" stop-color="#136aba" stop-opacity="0"/></radialGradient>
 <radialGradient id="a"><stop stop-color="#2be3f1" stop-opacity=".14"/><stop offset="1" stop-color="#267cff" stop-opacity="0"/></radialGradient>
</defs>
<ellipse cx="288" cy="210" rx="286" ry="206" fill="url(#l)"/>
<ellipse cx="420" cy="250" rx="298" ry="224" fill="url(#r)"/>
<ellipse cx="389" cy="208" rx="108" ry="94" fill="url(#a)"/>
</svg>
SVG
# Rounded lettering drawn as strokes so that font substitution never shifts it.
rsvg-convert -w 384 -o "$out/word.png" <<'SVG'
<svg xmlns="http://www.w3.org/2000/svg" width="192" height="40" viewBox="0 0 192 40">
<g fill="none" stroke="#f6f9ff" stroke-width="4.3" stroke-linecap="round" stroke-linejoin="round">
 <path d="M5 6L12 31Q13 35 15 31L22 11L29 31Q31 35 32 31L39 6"/>
 <path id="e" d="M60 30A10 10 0 1 1 62 22H43"/>
 <use xmlns:xlink="http://www.w3.org/1999/xlink" xlink:href="#e" x="25"/>
 <path d="M94 32V13M94 21C94 10 111 9 111 21V32"/>
 <g stroke="#a9d8fa" stroke-width="3.1">
 <ellipse cx="142" cy="19.5" rx="12.5" ry="13.5"/>
 <path d="M182 9C177 4 164 5 164 12C164 21 183 17 183 26C183 34 170 36 163 29"/>
 </g>
</g>
</svg>
SVG
rsvg-convert -w 332 -o "$out/track.png" <<'SVG'
<svg xmlns="http://www.w3.org/2000/svg" width="166" height="4"><rect width="166" height="4" rx="2" fill="#758acc" opacity=".29"/></svg>
SVG
rsvg-convert -w 128 -o "$out/comet.png" <<'SVG'
<svg xmlns="http://www.w3.org/2000/svg" width="64" height="4">
<defs><linearGradient id="s"><stop stop-color="#9273ff"/><stop offset=".58" stop-color="#8ecaff"/><stop offset="1" stop-color="#67ffde"/></linearGradient></defs>
<rect width="64" height="4" rx="2" fill="url(#s)"/></svg>
SVG
