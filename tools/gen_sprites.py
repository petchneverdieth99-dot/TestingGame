#!/usr/bin/env python3
"""Generate.io character sprite frames (PNG sheets for the repo + Rust data).

Draws cute chibi pixel-art characters at 6x supersampling with Pillow:
  - hero_* : 4-frame walk cycles for DOWN / UP / SIDE (flip SIDE for left)
  - bot_*  : enemy robot, same scheme
  - slime_*: 4 expression frames (normal / blink / eat / happy), tintable
  - snake_*: 3 head frames (closed / open / tongue), tintable, facing right
  - pet_*  : cat companion, 4-frame walk cycle

Outputs:
  assets/sprites/<name>_sheet.png      (contact sheets, for inspection)
  assets/sprites/preview_all.png       (everything on one dark sheet)
  src/sprites_data.rs                  (raw RGBA arrays embedded in the game)
"""
import os, math
from PIL import Image, ImageDraw

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
SS = 6  # supersample factor

def canvas(w, h):
    return Image.new("RGBA", (w * SS, h * SS), (0, 0, 0, 0))

def finish(img, w, h):
    return img.resize((w, h), Image.NEAREST)

def ell(d, box, fill=None, outline=None, ow=5):
    d.ellipse([box[0]*SS, box[1]*SS, box[2]*SS, box[3]*SS], fill=fill, outline=outline, width=ow)
def rect(d, box, fill=None, outline=None, ow=5):
    d.rectangle([box[0]*SS, box[1]*SS, box[2]*SS, box[3]*SS], fill=fill, outline=outline, width=ow)
def poly(d, pts, fill=None, outline=None, ow=5):
    d.polygon([(x*SS, y*SS) for x, y in pts], fill=fill, outline=outline, width=ow)
def line(d, pts, fill, wdt=4):
    d.line([(x*SS, y*SS) for x, y in pts], fill=fill, width=wdt*SS//2)

OUT = (34, 30, 42, 255)

HERO = dict(skin=(255,214,171,255), hair=(104,62,30,255), cloth=(52,128,246,255),
            cloth_d=(36,92,190,255), pants=(70,78,104,255), boots=(96,58,32,255),
            pack=(246,176,52,255), cheek=(255,150,150,180))
BOT = dict(skin=(214,222,236,255), hair=(52,58,72,255), cloth=(232,72,84,255),
           cloth_d=(178,44,60,255), pants=(58,62,78,255), boots=(40,44,56,255),
           pack=(90,98,120,255), cheek=(120,230,255,200))

# walk cycle: (legL_dx, legR_dx, bob, armL_dx, armR_dx, footL_dy, footR_dy)
WALK = [(5,-5,0,-4,4,2,0), (0,0,-2,3,-3,0,0), (-5,5,0,4,-4,0,2), (0,0,1,-3,3,0,1)]

def humanoid(pal, direction, frame):
    """24x24 chibi humanoid. direction: 'down' | 'up' | 'side'."""
    img = canvas(24, 24); d = ImageDraw.Draw(img)
    cx = 12.0
    ldx, rdx, bob, adx, ardx, fdy_l, fdy_r = WALK[frame % 4]
    # legs + boots
    for lx, dx, fdy in ((cx-4.2, ldx, fdy_l), (cx+1.6, rdx, fdy_r)):
        x = lx + dx*0.55
        rect(d, [x, 18.5+bob*0.3, x+2.6, 21.6], pal['pants'], OUT, 3)
        rect(d, [x-0.3, 21.0+fdy*0.5, x+2.9, 23.2], pal['boots'], OUT, 3)
    # arms (behind body for up/down, swinging for side)
    # body tunic
    body = (cx-5.2, 12.6+bob*0.3, cx+5.2, 19.2+bob*0.3)
    poly(d, [(body[0], body[1]), (body[2], body[1]), (body[2]+0.8, body[3]), (body[0]-0.8, body[3])],
         pal['cloth'], OUT, 4)
    rect(d, [body[0]-0.7, body[3]-2.2, body[2]+0.7, body[3]-0.8], (70,48,28,255), None)
    if direction in ('down', 'up'):
        for ax, ad in ((body[0]-2.6, adx), (body[2]+0.2, ardx)):
            rect(d, [ax+ad*0.4, body[1]+0.6, ax+2.4+ad*0.4, body[1]+5.4], pal['skin'], OUT, 3)
            rect(d, [ax+ad*0.4, body[1]+0.6, ax+2.4+ad*0.4, body[1]+2.2], pal['cloth'], OUT, 3)
    else:  # side: one swinging arm in front
        rect(d, [cx+1.2+adx*0.7, body[1]+0.8, cx+3.8+adx*0.7, body[1]+5.6], pal['skin'], OUT, 3)
        rect(d, [cx+1.2+adx*0.7, body[1]+0.8, cx+3.8+adx*0.7, body[1]+2.4], pal['cloth_d'], OUT, 3)
    # head
    hy = 1.6 + bob*0.3
    ell(d, [cx-5.6, hy, cx+5.6, hy+11.2], pal['skin'], OUT, 4)
    if direction == 'up':
        # back of head: hair covers most of it
        ell(d, [cx-5.6, hy, cx+5.6, hy+9.6], pal['hair'], OUT, 4)
        rect(d, [cx-4.4, hy+6.5, cx+4.4, hy+11.0], pal['hair'], None)
        # backpack
        rect(d, [cx-3.6, 13.4, cx+3.6, 18.6], pal['pack'], OUT, 4)
        rect(d, [cx-3.6, 13.4, cx+3.6, 15.2], pal['cloth_d'], OUT, 3)
    else:
        # hair cap with jagged fringe
        ell(d, [cx-5.8, hy-0.4, cx+5.8, hy+5.6], pal['hair'], OUT, 4)
        for i, hx in enumerate((-4.6, -2.2, 0.4, 3.0)):
            poly(d, [(cx+hx, hy+4.2), (cx+hx+2.0, hy+4.2), (cx+hx+0.9, hy+6.3)], pal['hair'], None)
        if direction == 'down':
            blink = (frame == 1)
            for ex in (cx-3.2, cx+1.6):
                if blink:
                    line(d, [(ex, hy+7.2), (ex+1.6, hy+7.2)], OUT, 4)
                else:
                    ell(d, [ex, hy+6.2, ex+1.7, hy+8.4], OUT, None)
                    ell(d, [ex+0.5, hy+6.6, ex+1.2, hy+7.3], (255,255,255,255), None)
            ell(d, [cx-4.8, hy+8.2, cx-2.4, hy+9.6], pal['cheek'], None)
            ell(d, [cx+2.6, hy+8.2, cx+5.0, hy+9.6], pal['cheek'], None)
            line(d, [(cx-1.0, hy+9.4), (cx+0.4, hy+10.0), (cx+1.6, hy+9.4)], OUT, 3)
        else:  # side profile
            ell(d, [cx+1.4, hy+6.2, cx+3.2, hy+8.5], OUT, None)
            ell(d, [cx+2.0, hy+6.6, cx+2.7, hy+7.4], (255,255,255,255), None)
            rect(d, [cx+4.8, hy+7.4, cx+6.0, hy+8.6], pal['skin'], OUT, 3)  # nose
            line(d, [(cx+2.6, hy+9.6), (cx+4.0, hy+9.9)], OUT, 3)
            rect(d, [cx-5.8, hy+2.6, cx-3.4, hy+8.8], pal['hair'], OUT, 3)  # back hair
    return finish(img, 24, 24)

def robotify(img, pal):
    """Overlay robot features on a bot frame (drawn fresh instead: simpler)."""
    return img

def bot_frame(direction, frame):
    pal = BOT
    img = canvas(24, 24); d = ImageDraw.Draw(img)
    cx = 12.0
    ldx, rdx, bob, adx, ardx, fdy_l, fdy_r = WALK[frame % 4]
    for lx, dx, fdy in ((cx-4.2, ldx, fdy_l), (cx+1.6, rdx, fdy_r)):
        x = lx + dx*0.55
        rect(d, [x, 18.5+bob*0.3, x+2.6, 21.4], pal['pants'], OUT, 3)
        rect(d, [x-0.4, 21.2+fdy*0.5, x+3.0, 23.4], pal['boots'], OUT, 3)
    body = (cx-5.4, 12.6+bob*0.3, cx+5.4, 19.4+bob*0.3)
    poly(d, [(body[0], body[1]), (body[2], body[1]), (body[2]+0.9, body[3]), (body[0]-0.9, body[3])],
         pal['cloth'], OUT, 4)
    ell(d, [cx-1.3, body[1]+1.8, cx+1.3, body[1]+4.4], (255,214,90,255), OUT, 3)  # chest core
    if direction in ('down', 'up'):
        for ax, ad in ((body[0]-2.8, adx), (body[2]+0.4, ardx)):
            rect(d, [ax+ad*0.4, body[1]+0.6, ax+2.4+ad*0.4, body[1]+5.6], pal['skin'], OUT, 3)
            ell(d, [ax+ad*0.4+0.4, body[1]+5.2, ax+ad*0.4+2.0, body[1]+6.8], pal['hair'], OUT, 3)
    else:
        rect(d, [cx+1.4+adx*0.7, body[1]+0.8, cx+4.0+adx*0.7, body[1]+5.8], pal['skin'], OUT, 3)
        ell(d, [cx+2.2+adx*0.7, body[1]+5.4, cx+3.8+adx*0.7, body[1]+7.0], pal['hair'], OUT, 3)
    hy = 2.2 + bob*0.3
    rect(d, [cx-5.2, hy, cx+5.2, hy+10.6], pal['skin'], OUT, 4)  # metal head
    rect(d, [cx-5.2, hy, cx+5.2, hy+2.0], pal['cloth_d'], OUT, 3)
    line(d, [(cx, hy-2.2), (cx, hy)], OUT, 4)  # antenna
    ell(d, [cx-1.1, hy-3.6, cx+1.1, hy-1.4], (255,214,90,255), OUT, 3)
    if direction == 'down':
        rect(d, [cx-4.0, hy+3.4, cx+4.0, hy+7.6], (22,26,36,255), OUT, 3)  # visor
        blink = (frame == 1)
        for ex in (cx-2.8, cx+1.2):
            if blink:
                line(d, [(ex, hy+5.6), (ex+1.6, hy+5.6)], (110,240,255,255), 4)
            else:
                ell(d, [ex, hy+4.6, ex+1.7, hy+6.8], (110,240,255,255), None)
        rect(d, [cx-1.6, hy+8.6, cx+1.6, hy+9.6], pal['cloth_d'], None)  # mouth grille
    elif direction == 'side':
        rect(d, [cx+0.4, hy+3.4, cx+5.2, hy+7.6], (22,26,36,255), OUT, 3)
        ell(d, [cx+2.6, hy+4.6, cx+4.3, hy+6.8], (110,240,255,255), None)
        rect(d, [cx+2.2, hy+8.6, cx+4.2, hy+9.6], pal['cloth_d'], None)
    else:
        rect(d, [cx-3.4, 13.6, cx+3.4, 18.2], pal['pack'], OUT, 4)  # back unit
    return finish(img, 24, 24)

def slime_frame(kind):
    """24x24 tintable slime. kind: 0 normal, 1 blink, 2 eat, 3 happy."""
    img = canvas(24, 24); d = ImageDraw.Draw(img)
    squash = {0:0, 1:1, 2:-2, 3:-1}[kind]
    w = 9.2 + squash*0.7
    top = 4.5 - squash*0.8
    bot = 21.5
    base = (243,245,250,255)
    # dome + body
    d.pieslice([ (12-w)*SS, top*SS, (12+w)*SS, (top + (bot-top))*SS ], 180, 360, fill=base, outline=OUT, width=4)
    rect(d, [12-w, top + (bot-top)/2 - 0.3, 12+w, bot], base, None)
    line(d, [(12-w, bot), (12+w, bot)], OUT, 4)
    rect(d, [12-w, top + (bot-top)/2 - 0.3, 12-w+0.5, bot], OUT, None)
    rect(d, [12+w-0.5, top + (bot-top)/2 - 0.3, 12+w, bot], OUT, None)
    ell(d, [7.4, top+2.2, 10.6, top+5.2], (255,255,255,220), None)  # highlight
    ey = top + 7.0
    # cheeks
    ell(d, [6.0, ey+2.4, 8.8, ey+4.6], (255,150,170,170), None)
    ell(d, [15.2, ey+2.4, 18.0, ey+4.6], (255,150,170,170), None)
    my = ey + 2.8
    if kind == 1:  # blink
        line(d, [(8.2, ey+1.6), (10.2, ey+1.6)], OUT, 4)
        line(d, [(13.8, ey+1.6), (15.8, ey+1.6)], OUT, 4)
        line(d, [(11.2, my), (12.8, my)], OUT, 3)
    elif kind == 2:  # eat (wide open)
        for ex in (8.2, 13.8):
            ell(d, [ex, ey, ex+2.0, ey+2.6], OUT, None)
            ell(d, [ex+0.6, ey+0.4, ex+1.3, ey+1.1], (255,255,255,255), None)
        ell(d, [10.4, my-0.6, 13.6, my+3.0], OUT, None)
        ell(d, [11.2, my+1.2, 12.8, my+2.8], (255,120,140,255), None)
    elif kind == 3:  # happy
        line(d, [(8.2, ey+2.2), (9.2, ey+0.6), (10.2, ey+2.2)], OUT, 4)
        line(d, [(13.8, ey+2.2), (14.8, ey+0.6), (15.8, ey+2.2)], OUT, 4)
        ell(d, [10.2, my-0.8, 13.8, my+2.4], (90,40,50,255), None)
        ell(d, [11.0, my+0.8, 13.0, my+2.2], (255,130,150,255), None)
    else:
        for ex in (8.2, 13.8):
            ell(d, [ex, ey, ex+2.0, ey+2.8], OUT, None)
            ell(d, [ex+0.6, ey+0.4, ex+1.3, ey+1.2], (255,255,255,255), None)
        line(d, [(11.2, my+0.2), (12.0, my+0.9), (13.0, my+0.2)], OUT, 3)
    return finish(img, 24, 24)

def snake_frame(kind):
    """22x22 tintable snake head facing right. kind: 0 closed, 1 open, 2 tongue."""
    img = canvas(22, 22); d = ImageDraw.Draw(img)
    base = (246,248,252,255); stripe = (205,212,226,255)
    # head: rounded dome wider at back, tapered snout
    poly(d, [(2.5, 9.0), (4.5, 6.0), (9.0, 4.6), (14.5, 5.4), (18.5, 8.0), (19.6, 11.0),
             (18.5, 14.0), (14.0, 16.2), (8.5, 16.6), (4.2, 15.0), (2.5, 12.0)], base, OUT, 4)
    for sx in (5.5, 8.5, 11.5):  # soft scale stripes
        line(d, [(sx, 5.8), (sx-1.0, 15.6)], stripe, 4)
    # eye (big, cute)
    ell(d, [11.2, 6.8, 15.0, 10.6], (255,255,255,255), OUT, 3)
    ell(d, [12.4, 8.0, 14.4, 10.2], OUT, None)
    ell(d, [13.0, 8.3, 13.8, 9.1], (255,255,255,255), None)
    ell(d, [17.2, 10.4, 18.2, 11.4], OUT, None)  # nostril
    if kind == 1:  # open jaw
        poly(d, [(10.5, 13.6), (19.8, 14.8), (19.0, 18.6), (11.5, 16.8)], base, OUT, 4)
        poly(d, [(12.2, 14.4), (18.8, 15.4), (18.2, 17.6), (12.8, 16.2)], (110,40,50,255), None)
        ell(d, [14.6, 15.6, 17.4, 17.2], (255,130,150,255), None)
        line(d, [(15.0, 14.0), (19.6, 13.4)], OUT, 3)
    elif kind == 2:  # tongue
        line(d, [(19.0, 12.4), (21.2, 12.4)], (232,60,80,255), 4)
        line(d, [(21.2, 12.4), (22.0, 11.2)], (232,60,80,255), 3)
        line(d, [(21.2, 12.4), (22.0, 13.6)], (232,60,80,255), 3)
        line(d, [(15.5, 13.8), (19.2, 12.8)], OUT, 3)
    else:
        line(d, [(15.5, 13.8), (19.2, 12.8)], OUT, 3)
    return finish(img, 22, 22)

def pet_frame(frame):
    """18x18 orange cat, side walk cycle facing right."""
    img = canvas(18, 18); d = ImageDraw.Draw(img)
    step = [-1, 0, 1, 0][frame % 4] * 1.1
    bob = [0, -1, 0, 1][frame % 4] * 0.5
    fur = (250,168,74,255); fur_d = (222,128,44,255); cream = (255,238,210,255)
    # tail wagging
    wag = [-2.5, 0, 2.5, 0][frame % 4]
    line(d, [(3.2, 9.5+bob), (1.2, 6.0+bob+wag*0.4), (1.8, 3.4+wag)], fur, 7)
    # legs
    for lx, dx in ((5.4, step), (8.0, -step), (11.2, -step), (13.6, step)):
        rect(d, [lx+dx*0.5, 12.6+bob, lx+dx*0.5+1.9, 16.4], fur, OUT, 3)
    # body
    ell(d, [4.4, 8.2+bob, 14.6, 14.4+bob], fur, OUT, 4)
    ell(d, [7.6, 10.8+bob, 12.4, 13.8+bob], cream, None)
    # head
    ell(d, [12.2, 4.6+bob, 17.8, 10.8+bob], fur, OUT, 4)
    poly(d, [(12.8, 5.6+bob), (14.0, 2.4+bob), (15.2, 5.2+bob)], fur, OUT, 3)  # ear L
    poly(d, [(15.2, 5.0+bob), (16.6, 2.8+bob), (17.2, 6.0+bob)], fur, OUT, 3)  # ear R
    poly(d, [(13.6, 4.8+bob), (14.1, 3.6+bob), (14.7, 4.8+bob)], (255,170,180,255), None)
    ell(d, [15.4, 6.8+bob, 16.6, 8.2+bob], OUT, None)  # eye
    ell(d, [15.9, 7.1+bob, 16.3, 7.7+bob], (255,255,255,255), None)
    line(d, [(16.2, 8.8+bob), (17.2, 9.1+bob)], OUT, 3)  # mouth
    line(d, [(16.8, 9.4+bob), (17.9, 9.2+bob)], OUT, 2)
    return finish(img, 18, 18)

SPRITES = {}
for name, frames in [
    ("hero_down", [humanoid(HERO, 'down', f) for f in range(4)]),
    ("hero_up",   [humanoid(HERO, 'up', f) for f in range(4)]),
    ("hero_side", [humanoid(HERO, 'side', f) for f in range(4)]),
    ("bot_down",  [bot_frame('down', f) for f in range(4)]),
    ("bot_up",    [bot_frame('up', f) for f in range(4)]),
    ("bot_side",  [bot_frame('side', f) for f in range(4)]),
    ("slime",     [slime_frame(f) for f in range(4)]),
    ("snake",     [snake_frame(f) for f in range(3)]),
    ("pet",       [pet_frame(f) for f in range(4)]),
]:
    SPRITES[name] = frames

os.makedirs(os.path.join(ROOT, "assets/sprites"), exist_ok=True)

def contact(name, frames, scale=6, bg=(28,30,44,255)):
    w, h = frames[0].size
    sheet = Image.new("RGBA", (w*len(frames)*scale, h*scale), bg)
    for i, fr in enumerate(frames):
        big = fr.resize((w*scale, h*scale), Image.NEAREST)
        sheet.paste(big, (i*w*scale, 0), big)
    path = os.path.join(ROOT, "assets/sprites", f"{name}_sheet.png")
    sheet.save(path)
    return sheet

sheets = {n: contact(n, f) for n, f in SPRITES.items()}

# big preview sheet
rows = list(SPRITES.items())
row_h = max(s.height for s in sheets.values()) + 10
col_w = max(s.width for s in sheets.values())
prev = Image.new("RGBA", (col_w, row_h*len(rows)), (18,20,32,255))
for i, (n, _) in enumerate(rows):
    prev.paste(sheets[n], (0, i*row_h), sheets[n])
prev.save(os.path.join(ROOT, "assets/sprites/preview_all.png"))

# ---- Rust data ----
def rust_bytes(img):
    data = img.tobytes()
    return ",".join(str(b) for b in data)

out = []
out.append("// GENERATED by tools/gen_sprites.py - do not edit by hand.")
out.append("// Sprite frames embedded in the game (RGBA8). Regenerate: python3 tools/gen_sprites.py\n")
out.append("pub struct Sprite { pub w: u32, pub h: u32, pub rgba: &'static [u8] }\n")
const_map = {
    "hero_down": "HERO_DOWN", "hero_up": "HERO_UP", "hero_side": "HERO_SIDE",
    "bot_down": "BOT_DOWN", "bot_up": "BOT_UP", "bot_side": "BOT_SIDE",
    "slime": "SLIME", "snake": "SNAKE_HEAD", "pet": "PET",
}
for name, frames in SPRITES.items():
    cname = const_map[name]
    refs = []
    for i, fr in enumerate(frames):
        w, h = fr.size
        data_name = f"{cname}_{i}_DATA"
        out.append(f"static {data_name}: [u8; {w*h*4}] = [{rust_bytes(fr)}];")
        out.append(f"static {cname}_{i}: Sprite = Sprite {{ w: {w}, h: {h}, rgba: &{data_name} }};")
        refs.append(f"&{cname}_{i}")
    out.append(f"pub static {cname}: [&Sprite; {len(frames)}] = [{','.join(refs)}];\n")

with open(os.path.join(ROOT, "src/sprites_data.rs"), "w") as f:
    f.write("\n".join(out))
print("OK sprites:", {n: len(f) for n, f in SPRITES.items()})
