"""FORGE v0.4 landscapes. Run from the project root with NumPy and Pillow.

python tools/collection.py [--preview] [optional wallpaper name]
"""
from pathlib import Path
import sys

import numpy as np
from PIL import Image
import wallpapers as art
from wallpapers import X, Y, WIDTH as W, HEIGHT as H, sat, lerp, grad, rgb, distance, noise, fbm, ridge

ROOT = Path(__file__).resolve().parents[1]
OUT = ROOT / ('work/collection' if art.PREVIEW else 'assets/walls')
OUT.mkdir(parents=True, exist_ok=True)


def save(im, name, grain):
    im += rng.standard_normal((H, W, 1), dtype='f')*grain
    pic = Image.fromarray(im.clip(0, 255).astype('uint8'))
    target = OUT / (name+'.jpg')
    for quality in (96, 94, 92, 90, 88):
        pic.save(target, optimize=True, quality=quality, subsampling=0)
        if target.stat().st_size < 895*1024:
            break
    print(name, pic.size, target.stat().st_size, flush=True)


def stars(n, intensity):
    field = np.zeros((H, W, 1), 'f')
    ry, rx = np.mgrid[-8:9, -8:9].astype('f')
    d2 = rx**2+ry**2
    for i in range(n):
        x, y = rng.integers(8, W-8), rng.integers(8, H-8)
        lum = rng.random()**3
        r = (.29+lum*.46)*W/1600
        val = np.exp(-d2/r**2)
        if lum > .985:
            val += .17*np.exp(-np.sqrt(d2)*.39)
        field[y-8:y+9,x-8:x+9,0] += val*intensity*(.2+.8*lum)
    return field


def aurora():
    im = grad([(0,'040819'),(.31,'061e32'),(.64,'276b76'),(.8,'84c7be')])+stars(3100, 236)
    im = lerp(im, rgb('124869'), sat(fbm(6,6,6)*.17)*.43)
    # Perspective-converging rays within magnetic curtains
    for j in range(3):
        u = X + (Y-.38)*(.28*(.38-X)-.072)
        phase = .4*np.sin(8*u+.2)+.085*np.sin(u*20+.9)
        g = u - (j-1)*.025
        edge = .33 + j*.1 + .21*np.cos(5.3*g-1.25) + .023*np.cos(14*g+phase) + .015*np.sin(36*g+4*phase)
        edge += .006*np.sin(g*81)+.012*np.sin(g*49+phase*7)
        dr = edge-Y
        path = ((u*W).astype('i')%W)
        var = fbm(36,1,6,.76,(W,1)).ravel()[path]
        bright = .3+.7*sat(.66+.45*np.cos(8.4*u-1+j)+.24*var)
        speed = .085+.04*np.sin(u*15-3*j)+.05*j
        green = np.exp(-np.maximum(dr,0)/speed)*sat(.36+dr*35)
        green *= bright*sat(1-.89*Y)
        purple = np.exp(-((dr-.24)/.14)**2)*sat(.43+.24*var)
        im += rgb('4ffdb3')*(green*(.36+.25*j))[...,None]
        im += rgb('602d86')*(purple*.31)[...,None]
    im = lerp(im,rgb('6bc6ce'),np.exp(-distance(.27,.77)*4)*.71)
    art.mountain(im,[.63,.68,.614,.65,.62,.61,.57,.50,.58,.55,.62,.61,.64,.55],.014,'0f293e','69bea4',.8,.24,snow=('326288','c9fbef'))
    im=lerp(im, rgb('4b8d9e'),sat((Y-.60)*6)*.67)
    art.mountain(im,[(0,.53),(.1,.59),(.12,.56),(.19,.66),(.24,.65),(.36,.76),(.42,.72),(.46,.75),(.61,.68),(.72,.62),(.75,.65),(.82,.53),(.85,.58),(.92,.45),(1,.50)],.017,'081426','214266',.75,.3,snow=('132e49','659da1'))
    im=lerp(im, rgb('1b5260'),sat((Y-.64)*5)*.72)
    art.pines(im,[.65,.69,.74,.8,.795,.9,.815,.88,.78,.75,.62],'06101d',.032)
    im=lerp(im, rgb('103646'),sat((Y-.73)*8)*.42)
    art.pines(im,[.76,.85,.91,.94,.98,.91,.875,.84,.72],'040b17',.078)
    save(im,'aurora',1.24)


def silk():
    im = grad([(0,'070408'),(.5,'1c040c'),(1,'06050a')]) + np.zeros((1,W,1),'f')
    # Backlit fabric, with a changing tangent and alternating rough and mirror-like creases.
    for j, (elevation, slope, shift, height, scale, light) in enumerate([
        (.27, -.22, 1.65, .084, .095, .42),(.33,-.20,1.41,.125,.18,.57),
        (.34,-.24,1.07,.135,.22,.85),(.41,-.21,.85,.21,.19,.91),
        (.515,-.23,.45,.24,.19,1.),(.57,-.30,.37,.26,.165,.88),
        (.665,-.27,.35,.29,.21,.83),(.88,-.23,.7,.22,.34,.54)]):
        u = X*6.3+shift
        edge = elevation + slope*(X-.5)+height*(np.sin(u)+.19*np.sin(1.85*u-.36))
        depth = np.maximum(0,Y-edge)
        a = depth/scale
        theta = (X*6.7+j*.56 + .76*np.sin(u) + a*(.64+.43*np.cos(u)))
        diffuse = (.52+.48*np.sin(theta))**1.6
        sheen = np.exp(-((a-.14-.072*np.sin(4*u))/.16)**2)
        fold = np.exp(-a*1.52)
        shine = np.exp(-a*38)
        value = (1.12*diffuse+.1)*fold+.34*sheen*diffuse+.13*shine
        value += .11*sat(np.cos(theta*1.6+2))*fold
        value += .023*np.sin((depth+.028*np.sin(theta*2))*1647)*fold
        value *= light
        col = grad([(0,'080509'),(.15,'300210'),(.33,'780019'),(.63,'cf0626'),(1,'ff3045'),(1.53,'ffa589')],value)
        col += rgb('ff9283')*(shine*(diffuse+.08)*.26)[...,None]
        im=lerp(im,col,sat((Y-edge)*H+.5))
    save(im,'silk',1.2)


def bloom():
    x,y=.395,.369
    d=distance(x,y)
    im=grad([(0,'8d85ae'),(.27,'ecacb1'),(.53,'ffd3ac'),(.68,'ffcdb0')])
    im=lerp(im,rgb('ffe3ad'),np.exp(-d*4.2))
    im=lerp(im,rgb('ffefc7'),sat(fbm(4,22)*.11)*.6)
    disk = sat((.096-d)*H+.6)
    for j,(pts,amp,base) in enumerate([
        ([.36,.40,.42,.40,.47,.45,.50,.43,.41,.35,.39,.33],.011,'d994a6'),
        ([.41,.45,.42,.49,.52,.51,.49,.51,.41,.46,.39],.009,'b37f9e'),
        ([.44,.47,.51,.55,.57,.54,.57,.5,.55,.46,.41],.008,'8e6a94'),
        ([.565,.57,.59,.63,.61,.62,.565,.54,.475,.49],.007,'705889'),
        ([.42,.52,.575,.62,.65,.68,.63,.56,.53],.006,'524376'),
        ([.52,.6,.64,.69,.72,.745,.679,.625,.58],.004,'3b3564')]):
        h = ridge(pts,amp,13)
        disk *= sat((h-Y)*H+.5)
        mist=(Y-h)*6.8+.18*fbm(6,25,4)
        color = lerp(rgb(base),rgb('ffbaae'),sat(mist)*(.62-j*.06))
        im=lerp(im,color,sat((Y-h)*H+.5))
        im=lerp(im,rgb('ffc7a0'),np.exp(-d*5)*(.56-j*.071))
    im=lerp(im,grad([(.29,'fffce5'),(.46,'ffdf9d')]),disk)
    shore = int(H*.647)
    water = sat(Y-.647)
    wave = fbm(14,340,4,.64)
    ripple = (wave*water*.053+.004*wave)*H
    lookup = (2*shore-np.arange(H)[:,None]+ripple).astype('i').clip(0,shore-1)
    refl = im[lookup,np.arange(W)]
    refl = lerp(refl,rgb('b68bad'),.23+water*1.6)
    shimmer=np.exp(-abs(X-x)*36)*sat(.75+wave*.48)
    refl=lerp(refl,rgb('fff1c8'),shimmer*.89)
    refl += wave[...,None]*3
    im[shore:]=refl[shore:]
    save(im,'bloom',1.14)


def orbital():
    u,v=(X-.66)*16/9,Y-2.015
    r = np.sqrt(u*u+v*v)-1.57
    light = np.exp(-abs(X-.684)*3.4)
    beam = np.exp(-abs(X-.684)*12.)
    field = fbm(9,5,8,.58)
    sky = grad([(0,'02040c'),(.7,'09182a')])+stars(5000,194)
    sky=lerp(sky,rgb('354377'),sat(field*.15+.19)*np.exp(-abs(X+.57*Y-.4)*7))
    def fade(dist):
        return np.exp(-abs(r)/dist)
    sky+=rgb('044abe')*(fade(.19)*light)[...,None]
    sky+=rgb('00a7ff')*(fade(.036)*light)[...,None]
    sky+=rgb('7bfdff')*(fade(.009)*(.21+light))[...,None]
    sea=grad([(0,'010508'),(1,'082955')],light*fade(.23))
    texture=fbm(26,33,7,.63)
    flow=fbm(15,12,6,.58)
    phase=X*44+flow*1.4+texture*.22
    clouds=sat((field+texture*.84+.5*np.cos(phase)-.11)*1.22)
    weather=(clouds*.69+sat((texture+.3)*.6)*.23)*light*(fade(.18)+.28*fade(.55))
    sea+=rgb('307db9')*weather[...,None]
    sea+=rgb('1193ed')*(fade(.037)*(.14+light))[...,None]
    sea+=rgb('8afaff')*(fade(.007)*light)[...,None]
    im=lerp(sky,sea,sat(.5-r*H))
    flash=distance(.684,.446)
    im+=rgb('3c99fd')*(np.exp(-flash*9)+np.exp(-flash*23))[...,None]
    im+=rgb('f7ffff')*(np.exp(-flash*58)*1.8+beam*np.exp(-abs(Y-.446)*740)*.77)[...,None]
    save(im,'orbital',1.3)


if __name__=='__main__':
    for fn,seed in zip((aurora,silk,bloom,orbital),(58,99,44,11)):
        names=[s for s in sys.argv[1:] if not s.startswith('--')]
        if names and fn.__name__ not in names:
            continue
        art.rng=rng=np.random.default_rng(seed)
        fn()
