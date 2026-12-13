# Sinh 3 phương án icon Messback phong cách "Liquid Glass" (sáng/tối) dạng SVG 1024x1024.
# Lưới macOS: thân 824x824 tại (100,100), bo góc 186. Hình bong bóng + chữ m giữ như icon hiện tại.
BUBBLE = ("M 512 196 A 300 292 0 1 1 404 768 C 372 786 330 802 280 808 "
          "C 300 784 316 754 322 722 A 300 292 0 0 1 512 196 Z")
M = "M 400 574 V 466 A 56 56 0 0 1 512 466 V 574 M 512 466 A 56 56 0 0 1 624 466 V 574"

V = {
 # name: (bg stops, orbs[(cx,cy,r,color,opacity)], glass tint, glass opacity, rim, m color, shadow color)
 "A-ocean": {
   "light": dict(bg=[("0","#5EC8FF"),("0.55","#2F7BF6"),("1","#3A3FD6")], orbs=[(300,260,260,"#9FE7FF",.55),(760,820,300,"#7B5CFF",.45)],
                 tint="#FFFFFF", glass=.22, rim=.95, m="#FFFFFF", shadow="#0B2A7A"),
   "dark":  dict(bg=[("0","#16325E"),("0.6","#0F1E44"),("1","#140F33")], orbs=[(300,260,260,"#2F7BF6",.45),(760,820,300,"#6A4BFF",.40)],
                 tint="#BFD9FF", glass=.16, rim=.75, m="#EAF3FF", shadow="#000000"),
 },
 "B-clear": {
   "light": dict(bg=[("0","#FBFCFF"),("1","#E7ECF7")], orbs=[(330,330,230,"#45A6FF",.55),(700,420,210,"#8B6BFF",.50),(560,760,230,"#FF7EB6",.35)],
                 tint="#FFFFFF", glass=.38, rim=1.0, m="#3F63E8", shadow="#5260A8"),
   "dark":  dict(bg=[("0","#2A2E38"),("1","#16181E")], orbs=[(330,330,230,"#2F7BF6",.55),(700,420,210,"#7B5CFF",.50),(560,760,230,"#E0569A",.35)],
                 tint="#FFFFFF", glass=.14, rim=.7, m="#FFFFFF", shadow="#000000"),
 },
 "C-aurora": {
   "light": dict(bg=[("0","#EAF1FF"),("1","#D9E2F5")], orbs=[(512,512,330,"#FFFFFF",.0)],
                 tint="url(#aur)", glass=.92, rim=.9, m="#FFFFFF", shadow="#3B3FB0"),
   "dark":  dict(bg=[("0","#1A1D29"),("1","#0C0D14")], orbs=[(512,560,320,"#4B57FF",.35)],
                 tint="url(#aur)", glass=.88, rim=.75, m="#FFFFFF", shadow="#000000"),
 },
}

def svg(p):
    stops="".join(f'<stop offset="{o}" stop-color="{c}"/>' for o,c in p["bg"])
    orbs="".join(f'<circle cx="{x}" cy="{y}" r="{r}" fill="{c}" fill-opacity="{a}"/>' for x,y,r,c,a in p["orbs"])
    tint=p["tint"]
    return f'''<svg xmlns="http://www.w3.org/2000/svg" width="1024" height="1024" viewBox="0 0 1024 1024">
<defs>
  <linearGradient id="bg" x1="0.1" y1="0" x2="0.9" y2="1">{stops}</linearGradient>
  <linearGradient id="aur" x1="0.15" y1="0.05" x2="0.85" y2="1">
    <stop offset="0" stop-color="#58C7FF"/><stop offset="0.5" stop-color="#4C6BFF"/><stop offset="1" stop-color="#9B5CFF"/></linearGradient>
  <clipPath id="body"><rect x="100" y="100" width="824" height="824" rx="186"/></clipPath>
  <filter id="blur80" x="-50%" y="-50%" width="200%" height="200%"><feGaussianBlur stdDeviation="80"/></filter>
  <filter id="drop" x="-30%" y="-30%" width="160%" height="160%"><feDropShadow dx="0" dy="22" stdDeviation="26" flood-color="{p['shadow']}" flood-opacity="0.35"/></filter>
  <filter id="iconShadow" x="-20%" y="-20%" width="140%" height="140%"><feDropShadow dx="0" dy="12" stdDeviation="14" flood-color="#000" flood-opacity="0.25"/></filter>
  <filter id="mglow" x="-30%" y="-30%" width="160%" height="160%"><feDropShadow dx="0" dy="4" stdDeviation="6" flood-color="#000" flood-opacity="0.18"/></filter>
  <!-- viền kính: sáng ở trên-trái, mờ dần xuống dưới-phải -->
  <linearGradient id="rim" x1="0.2" y1="0" x2="0.8" y2="1">
    <stop offset="0" stop-color="#FFFFFF" stop-opacity="{p['rim']}"/>
    <stop offset="0.45" stop-color="#FFFFFF" stop-opacity="{p['rim']*0.25:.2f}"/>
    <stop offset="1" stop-color="#FFFFFF" stop-opacity="{p['rim']*0.6:.2f}"/></linearGradient>
  <!-- vệt phản chiếu (specular) trên mặt kính -->
  <radialGradient id="spec" cx="0.32" cy="0.18" r="0.55">
    <stop offset="0" stop-color="#FFFFFF" stop-opacity="0.75"/><stop offset="0.55" stop-color="#FFFFFF" stop-opacity="0"/></radialGradient>
  <!-- bóng trong (inner shade) ở đáy bong bóng -->
  <linearGradient id="inner" x1="0" y1="0" x2="0" y2="1">
    <stop offset="0.55" stop-color="#000" stop-opacity="0"/><stop offset="1" stop-color="#000" stop-opacity="0.16"/></linearGradient>
  <!-- ánh kính trên nền khung -->
  <linearGradient id="sheen" x1="0" y1="0" x2="0" y2="1">
    <stop offset="0" stop-color="#FFFFFF" stop-opacity="0.28"/><stop offset="0.5" stop-color="#FFFFFF" stop-opacity="0"/></linearGradient>
  <path id="bub" d="{BUBBLE}"/>
</defs>
<g filter="url(#iconShadow)"><rect x="100" y="100" width="824" height="824" rx="186" fill="url(#bg)"/></g>
<g clip-path="url(#body)">
  <g filter="url(#blur80)">{orbs}</g>
  <rect x="100" y="100" width="824" height="824" fill="url(#sheen)"/>
</g>
<rect x="102" y="102" width="820" height="820" rx="184" fill="none" stroke="url(#rim)" stroke-width="4"/>
<g transform="translate(512 500) scale(0.93) translate(-512 -500)">
  <g filter="url(#drop)"><use href="#bub" fill="{tint}" fill-opacity="{p['glass']}"/></g>
  <use href="#bub" fill="url(#spec)"/>
  <use href="#bub" fill="url(#inner)"/>
  <use href="#bub" fill="none" stroke="url(#rim)" stroke-width="7"/>
  <path d="{M}" fill="none" stroke="{p['m']}" stroke-width="38" stroke-linecap="round" stroke-linejoin="round" filter="url(#mglow)"/>
</g>
</svg>'''

import os
for name, modes in V.items():
    for mode, p in modes.items():
        open(f"{name}-{mode}.svg","w").write(svg(p))
print("ok", sorted(f for f in os.listdir('.') if f.endswith('.svg')))
