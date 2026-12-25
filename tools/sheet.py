"""撮った画像を縮めて1枚に並べる。使い方: python tools/sheet.py 出力.jpg 名前 名前 ..."""
import sys
from PIL import Image

out, names = sys.argv[1], sys.argv[2:]
w, h = 1100, 619
rows = (len(names) + 1) // 2
sheet = Image.new("RGB", (w * 2, h * rows))
for i, n in enumerate(names):
    im = Image.open(f"shots/work/{n}.png").convert("RGB").resize((w, h), Image.LANCZOS)
    sheet.paste(im, (i % 2 * w, i // 2 * h))
sheet.save(out, quality=88)
