#!/usr/bin/env python3
"""Gera assets/print.png e assets/demo.gif (820x460) com PIL.

Cena: ponte de andaimes sobre o rio, com os dados reais da demo
(React 17.0.2 -> 19.1.0, 3 pranchas, risco máximo 3/5, ~24 h,
4 ocorrências de APIs depreciadas). O GIF anima a travessia de um
operário pelas pranchas e a água correndo embaixo.
"""
import math
import os

from PIL import Image, ImageDraw, ImageFont

RAIZ = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
LARG, ALT = 820, 460

CEU = (220, 238, 245)
RIO = (46, 127, 168)
ONDA = (191, 227, 242)
MARGEM = (125, 155, 106)
MARGEM_ESC = (93, 122, 78)
ACO = (109, 124, 132)
MADEIRA = (185, 141, 87)
MADEIRA_ESC = (110, 82, 48)
VERDE_OK = (143, 174, 124)
TINTA = (23, 63, 82)
LARANJA = (200, 85, 46)
PAPEL = (253, 246, 227)


def fonte(tamanho, negrito=False):
    candidatos = [
        "/usr/share/fonts/truetype/lato/Lato-Bold.ttf" if negrito
        else "/usr/share/fonts/truetype/lato/Lato-Regular.ttf",
        "/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf" if negrito
        else "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
    ]
    for caminho in candidatos:
        if os.path.exists(caminho):
            return ImageFont.truetype(caminho, tamanho)
    return ImageFont.load_default()


PRANCHAS = [
    ("1", "17.0.2 → 18.0.0", "risco 3/5 · ~12 h"),
    ("2", "18.0.0 → 19.0.0", "risco 3/5 · ~10 h"),
    ("3", "19.0.0 → 19.1.0", "risco 1/5 · ~2 h"),
]


def cena(quadro=0, total_quadros=12):
    img = Image.new("RGB", (LARG, ALT), CEU)
    d = ImageDraw.Draw(img)
    # título
    d.text((36, 26), "ARA 710 · Migrador de Framework", font=fonte(30, True), fill=TINTA)
    d.text((36, 64), "Uma major por prancha, sem pular o rio — React 17.0.2 → 19.1.0",
           font=fonte(17), fill=(64, 101, 122))
    # margens
    d.rectangle([0, 238, 128, 340], fill=MARGEM, outline=MARGEM_ESC, width=3)
    d.rectangle([692, 238, 820, 340], fill=MARGEM, outline=MARGEM_ESC, width=3)
    d.text((18, 252), "margem de cá", font=fonte(13), fill=(255, 255, 255))
    d.text((18, 272), "React 17", font=fonte(21, True), fill=(255, 255, 255))
    d.text((712, 252), "margem de lá", font=fonte(13), fill=(255, 255, 255))
    d.text((726, 272), "19.1.0", font=fonte(21, True), fill=(255, 255, 255))
    # rio
    d.rectangle([0, 340, LARG, ALT], fill=RIO)
    desloc = (quadro * 22) % 84
    for linha, y in enumerate((368, 404, 436)):
        for x in range(-84, LARG + 84, 84):
            xx = x + (desloc if linha % 2 == 0 else -desloc)
            d.arc([xx, y - 9, xx + 42, y + 9], 180, 360, fill=ONDA, width=3)
            d.arc([xx + 42, y - 9, xx + 84, y + 9], 0, 180, fill=ONDA, width=3)
    # andaimes: postes e travessas
    xs_postes = [150, 320, 500, 670]
    for x in xs_postes:
        d.rectangle([x - 4, 196, x + 4, 352], fill=ACO)
    d.rectangle([128, 292, 692, 299], fill=ACO)
    for a, b in zip(xs_postes, xs_postes[1:]):
        d.line([a, 292, b, 224], fill=ACO, width=4)
        d.line([a, 224, b, 292], fill=ACO, width=3)
    # pranchas numeradas
    progresso = quadro / max(total_quadros - 1, 1)
    for i, (num, versoes, risco) in enumerate(PRANCHAS):
        x0 = 138 + i * 186
        x1 = x0 + 168
        feita = progresso >= (i + 1) / len(PRANCHAS)
        cor = VERDE_OK if feita else MADEIRA
        d.rounded_rectangle([x0, 196, x1, 226], 5, fill=cor, outline=MADEIRA_ESC, width=3)
        for x in range(x0 + 24, x1 - 8, 26):
            d.line([x, 198, x, 224], fill=MADEIRA_ESC, width=2)
        cx = (x0 + x1) // 2
        d.ellipse([cx - 15, 156, cx + 15, 186], fill=LARANJA if i == 2 else TINTA)
        d.text((cx, 171), num, font=fonte(17, True), fill=(255, 255, 255), anchor="mm")
        d.text((cx, 238), versoes, font=fonte(15, True), fill=TINTA, anchor="ma")
        d.text((cx, 260), risco, font=fonte(13), fill=(64, 101, 122), anchor="ma")
    # operário atravessando (capacete laranja)
    ox = 96 + progresso * 628
    oy = 196
    passo = math.sin(quadro * 1.6) * 7
    d.line([ox, oy - 34, ox + passo, oy], fill=TINTA, width=5)       # perna
    d.line([ox, oy - 34, ox - passo, oy], fill=TINTA, width=5)       # perna
    d.line([ox, oy - 58, ox, oy - 34], fill=LARANJA, width=7)        # tronco
    d.line([ox, oy - 52, ox + 16, oy - 38 + passo / 2], fill=TINTA, width=4)  # braço
    d.ellipse([ox - 9, oy - 78, ox + 9, oy - 60], fill=(240, 200, 160))      # cabeça
    d.pieslice([ox - 11, oy - 84, ox + 11, oy - 62], 180, 360, fill=LARANJA)  # capacete
    # placa de obra com os números reais da demo
    d.rounded_rectangle([196, 372, 624, 446], 8, fill=PAPEL, outline=MADEIRA_ESC, width=3)
    d.text((410, 384), "loja-da-esquina · 3 pranchas · risco máximo 3/5 · ~24 h",
           font=fonte(16, True), fill=TINTA, anchor="ma")
    d.text((410, 410), "4 APIs depreciadas em 2 de 3 arquivos (ReactDOM.render…)",
           font=fonte(14), fill=(64, 101, 122), anchor="ma")
    return img


def main():
    assets = os.path.join(RAIZ, "assets")
    os.makedirs(assets, exist_ok=True)
    cena(quadro=6).save(os.path.join(assets, "print.png"))
    quadros = [cena(quadro=i) for i in range(12)]
    quadros[0].save(
        os.path.join(assets, "demo.gif"),
        save_all=True,
        append_images=quadros[1:],
        duration=180,
        loop=0,
    )
    print("assets/print.png e assets/demo.gif gerados (820x460, 12 quadros)")


if __name__ == "__main__":
    main()
