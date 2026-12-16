"""Generate original FORGE artwork. Python 3, NumPy and Pillow."""
import sys
from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw

ROOT = Path(__file__).resolve().parents[1]
PREVIEW = '--preview' in sys.argv
WIDTH = 1280 if PREVIEW else 2560
HEIGHT = WIDTH * 9 // 16
X = np.linspace(0, 1, WIDTH, dtype='f')[None, :]
Y = np.linspace(0, 1, HEIGHT, dtype='f')[:, None]


def rgb(value):
    return np.array(tuple(bytes.fromhex(value)), 'f')


def lerp(a, b, w):
    return a + (b - a) * w[..., None]


def sat(x):
    return np.clip(x, 0, 1)


def grad(values, t=Y):
    stops, cols = zip(*values)
    return np.stack([np.interp(t, stops, c) for c in zip(*map(rgb, cols))], axis=-1).astype('f')


def noise(w, h, size=(WIDTH, HEIGHT)):
    a = rng.standard_normal((h, w), dtype='f')
    return np.asarray(Image.fromarray(a).resize(size, Image.Resampling.BICUBIC))


def fbm(w, h, layers=6, p=.55, size=(WIDTH, HEIGHT), fold=False):
    result = 0
    for i in range(layers):
        n = noise(min(size[0], w << i), min(size[1], h << i), size)
        result = result + ((.67 - abs(n)) if fold else n) * p**i
    return result


def ridge(points, amp=.03, freq=12):
    pts = np.array(points)
    if pts.ndim == 1:
        pts = np.stack((np.linspace(0, 1, len(points)), pts), axis=-1)
    return np.interp(X, *pts.T).astype('f') + amp * fbm(freq, 1, 9, .56, (WIDTH, 1))


def distance(x, y):
    return np.sqrt(((X-x)*16/9)**2 + (Y-y)**2)


def output(im, name, grain=2.1):
    # Fine, luminance-only grain dithers all the long gradients.
    im += rng.standard_normal(im.shape[:2], dtype='f')[..., None] * grain
    img = Image.fromarray(np.clip(im, 0, 255).astype('uint8'))
    folder = ROOT / ('work/art' if PREVIEW else 'assets/walls')
    folder.mkdir(parents=True, exist_ok=True)
    img.save(folder / (name + '.jpg'), quality=95, subsampling=0, optimize=True)


def mountain(im, pts, rough, base, lit, strength=.72, sun=.75, size=.32, snow=None):
    """Synthesize a folded rock face, then illuminate ridges from the side."""
    r = ridge(pts, rough, 29)
    top = max(0, int(HEIGHT*r.min())-2)
    ht = min(HEIGHT-top, int(HEIGHT*(r.max()-r.min()+size)))
    shape = (WIDTH, ht)
    yy = Y[top:top+ht]
    elev = yy-r
    # Distort the rock strata into broken, diagonal spurs.
    z = fbm(24, 5, 7, .61, shape, True)
    dx = fbm(11, 5, 6, .53, shape)
    ix = np.indices(z.shape, dtype='i')
    path = ix[1]+(WIDTH * (.007*dx + .15 * (yy-.35))).astype('i')
    path = WIDTH-1-abs(WIDTH-1-abs(path))
    z = z[ix[0], path]
    dy, dx = np.gradient(z)
    face = np.tanh((-dx*np.sign(sun-X)-.18*dy)*WIDTH*.013)
    # Large smooth slopes and incised ravines.
    xs = np.arange(WIDTH)
    blur = np.interp(xs, xs[::14], r[0, ::14])
    slope = np.tanh(np.gradient(blur) * WIDTH * .66).astype('f')
    crest = np.exp(-np.maximum(elev, 0)*10)
    illumination = sat((.46*face + (.26*slope[path]+.26*slope)*np.sign(sun-X) + .18*z + .04))
    illumination *= (.06+.94*crest)*strength
    rock = lerp(rgb(base), rgb(lit), illumination)
    if snow:
        ice = sat((.6-(yy-r.min())*5 + .15*z-.37*dy*9 + .05*face)*6)
        rock = lerp(rock, lerp(rgb(snow[0]), rgb(snow[1]), sat(illumination*1.7)), ice)
    alpha = sat(elev*HEIGHT+.5)
    im[top:top+ht] = lerp(im[top:top+ht], rock, alpha)
    im[top+ht:] = rgb(base)


def pines(im, pts, shade, max_height, density=1., rough=.012, shore=None):
    r = ridge(pts, rough, 14)
    mask = Image.new("L", (WIDTH, HEIGHT))
    draw = ImageDraw.Draw(mask)
    b = (r[0] * HEIGHT).astype(int)
    draw.polygon([(0, HEIGHT), *zip(range(WIDTH), b.tolist()), (WIDTH,HEIGHT)], fill=255)
    for i in range(int(23*density/max_height)):
        x = rng.integers(WIDTH)
        height = max(2, int(max_height*HEIGHT*rng.uniform(.28, 1.)**2))
        if shore:
            height = int(height*sat((shore-r[0,x])/.04))
            if height < 2:
                continue
        y = b[x]-height
        sw = rng.uniform(.085,.18)
        lean = rng.uniform(-.055,.055)
        branches = max(4,min(70,height//2))
        left, right = [], []
        for j in range(branches):
            t = j/branches
            width = sw*height*t**.83
            cx = x + height*(1-t)*lean
            cy = y+height*t
            for direction, edge in [(-1,left),(1,right)]:
                edge.append((cx+width*.26*direction,cy))
                edge.append((cx+direction*width*rng.uniform(.45,1),cy+width*rng.uniform(.18,.58)))
        draw.polygon(left+right[::-1],fill=255)
        draw.line((x+height*lean,y,x,b[x]+height*.1),fill=255,width=max(1,int(height*.017)))
    im[np.asarray(mask)>0] = rgb(shade)


def ember():
    x,y=.752,.365
    d=distance(x,y)
    im=grad([(0,'424966'),(.24,'cd8c79'),(.42,'ffbf78'),(.63,'ffbd78')])
    im=lerp(im, rgb('ffc46b'), np.exp(-d*2.7))
    clouds=fbm(7,26,6,.59)
    im=lerp(im, rgb('ffd69c'),sat((clouds-.1)*.25)*sat((.51-Y)*4))
    im=lerp(im, rgb('fff0a4'),np.exp(-d*8))
    im=lerp(im, rgb('fffde8'),sat((.049-d)*HEIGHT+.5))
    mountain(im,[.4,.36,.42,.4,.39,.41,.46,.43,.475,.426,.395,.32],.012,'d88c66','fff0af')
    mountain(im,[.31,.34,.42,.39,.46,.44,.49,.51,.49,.46,.48,.415],.018,'b1624f','ffdb94')
    im=lerp(im, rgb('ffb25c'),sat((Y-.397)*5)*.65)
    mountain(im,[(0,.42),(.07,.34),(.12,.39),(.195,.195),(.24,.29),(.265,.275),(.33,.408),(.367,.374),(.455,.486),(.5,.445),(.58,.566),(.66,.55),(.75,.615),(.85,.524),(.94,.401),(1,.422)],.024,'643947','ff9853',1.2)
    im=lerp(im, rgb('ff9d51'),sat((Y-.43)*4)*.85)
    mountain(im,[.42,.47,.52,.475,.6,.58,.62,.67,.61,.565,.49,.46],.014,'623748','ff9859',.72)
    im=lerp(im, rgb('ff9746'),sat((Y-.51)*3.4)*.85)
    im=lerp(im, rgb('ffba6c'),np.exp(-d*4.6)*sat((Y-.41)*20)*.73)
    pines(im,[.54,.59,.64,.7,.73,.77,.73,.664,.615,.62,.53], '432938',.026,rough=.01)
    im=lerp(im, rgb('ec8450'),sat((Y-.58)*4)*.54)
    pines(im,[.62,.674,.703,.74,.8,.83,.8,.75,.69,.675,.6], '231e2e',.058)
    im=lerp(im, rgb('b4664c'),sat((Y-.7)*3)*.5)
    pines(im,[.73,.78,.86,.9,.94,.90,.85,.85,.78,.72], '101321',.14)
    pines(im,[.89,.95,.99,1.08,1.09,1.1,1.14,1.09,.89,.83], '080d17',.29)
    output(im,'ember')




def tide():
    sky = grad([(0,'122b41'),(.26,'497483'),(.495,'aac1bd'),(.6,'bfd5c8')])
    mist = fbm(4,16,6,.62)
    im = lerp(sky,rgb('c3d6d1'),sat(.15*mist+.08))
    im = lerp(im,rgb('ffd9bf'), np.exp(-distance(.36,.46)*4.8))
    mountain(im,[.29,.36,.41,.32,.42,.4,.3,.41,.28,.24],.017,'507589','f8dfce',.86,.35)
    im = lerp(im,rgb('aac8ce'),sat((Y-.31)*3)*.66)
    mountain(im,[.29,.27,.35,.32,.37,.38,.42,.37,.34,.32,.25,.295,.19,.215,.32,.24,.35,.28],.012,'193f56','93baba',.72,-.5,snow=('6f8a97','ffe5d2'))
    im = lerp(im,rgb('a9d4d2'),sat((Y-.31+.013*mist)*3.6)*.98)
    im = lerp(im,rgb('ffe4cf'),np.exp(-distance(.29,.465)*6.3)*.43)
    pines(im,[.26,.33,.39,.428,.50,.495,.514,.47,.43,.4,.365,.395], '163c4b',.026)
    im = lerp(im,rgb('b9dcda'),sat((Y-.39+.023*mist)*4.4)*.66)
    pines(im,[.36,.42,.46,.505,.55,.573,.52,.48,.45,.365,.34], '103342',.046,shore=.576)
    im = lerp(im,rgb('87bbbd'),sat((Y-.44+.015*mist)*6)*.59)
    pines(im,[.43,.478,.51,.56,.645,.72,.639,.539,.49,.41,.37], '092432',.064,shore=.576)
    im = lerp(im,rgb('82acb0'),sat((Y-.505+.015*mist)*6)*.41)
    # Reflect the shore and refract it in long, narrow wavelets.
    shore=int(HEIGHT*.576)
    water = np.clip(Y-.576,0,None)
    wave=fbm(15,256,4,.6)
    ripple = water**.8*wave*.021
    reflection=im[(shore*2 - np.arange(HEIGHT)[:,None] + HEIGHT*ripple).astype('i').clip(0,HEIGHT-1),np.arange(WIDTH)[None,:]]
    reflection *= np.array([.76,.97,.99],'f')
    reflection = lerp(reflection, rgb('006273'),sat(water)*.92)
    reflection = lerp(reflection,rgb('021d31'), sat((water-.235)*4.5)*.87)
    reflection += (wave*15*water)[...,None]
    im[shore:]=reflection[shore:]
    output(im,'tide',1.9)




def dusk():
    c = (.57,.373)
    rad = .235
    r = distance(*c)
    u,v = (X-c[0])*16/9, Y-c[1]
    im = grad([(0,'130e31'),(.34,'522874'),(.55,'bf609b'),(.7,'ffa783')])
    im = lerp(im, rgb('ba46d5'),sat(fbm(5,5)*.19)*np.exp(-abs(Y-.6*X)*6.2))
    im = lerp(im,rgb('ff91b4'),np.exp(-np.maximum(r-rad,0)*6.4)*.65)
    im = lerp(im,rgb('ffeaaf'),np.exp(-np.maximum(r-rad,0)*32)*.76)
    # A few bright stars sit over a quieter dust field.
    stars = np.zeros((HEIGHT,WIDTH),dtype='f')
    for _ in range(2100):
        x = rng.integers(8,WIDTH-8)
        y = rng.integers(8,int(.65*HEIGHT))
        l = rng.uniform(0,1)**2
        width = (.35+.59*l)*WIDTH/1600
        xx,yy=np.mgrid[-7:8,-7:8]
        s = np.exp(-(xx**2+yy**2)/width**2)
        if l > .978:
            s += np.exp(-np.sqrt(xx**2+yy**2)*.33)*.25
        stars[y-7:y+8,x-7:x+8]+=s*(65+155*l)
    im += stars[...,None]
    # A thin ellipse is drawn in two sections for correct occlusion.
    a = -.319
    s,t = u*np.cos(a)+v*np.sin(a),v*np.cos(a)-u*np.sin(a)
    band = np.sqrt(s*s + (t*5.6)**2)
    rings = sat(1-abs(band-.451)*107)*.6 + sat(1-abs(band-.49)*227)*.8
    rings += sat(1-abs(band-.522)*280)*.42 + sat(1-abs(band-.416)*14)*.24
    im = lerp(im,rgb('ffdfa0'),sat(rings)*(t<0))
    # Ultramarine night side, subtle solar crescent.
    z = np.sqrt(sat(1-(r/rad)**2))
    fill = grad([(-.24,'442162'),(-.12,'49246c'),(.04,'ab467f'),(.22,'fe9b90')],v+.23*u)
    light = sat((-u*.62-v*.83)/rad-z*1.15)
    fill = lerp(fill,rgb('ffb187'), light)
    fill = lerp(fill,rgb('fff0c7'),sat(1-(rad-r)*130)*sat(.48+light*.85))
    im = lerp(im,fill,sat((rad-r)*HEIGHT+.5))
    im = lerp(im,rgb('ffd4b3'),sat(rings)*(t>=0))
    moon = distance(.279,.207)
    im=lerp(im,rgb('fbacbd'),np.exp(-np.maximum(moon-.028,0)*40)*.2)
    im=lerp(im,grad([(.174,'f6b6d3'),(.239,'5d347d')]),sat((.028-moon)*HEIGHT+.5))
    im=lerp(im,rgb('ff9d77'),sat((Y-.46)*4.75))
    for pts,amp,base,haze in [
        ([.52,.56,.59,.54,.63,.6,.66,.64,.59,.54,.59,.57],.016,'c5628e','ff9a78'),
        ([.58,.6,.55,.62,.62,.68,.65,.69,.62,.67,.54,.5],.013,'773878','f77899'),
        ([.49,.57,.63,.61,.69,.68,.72,.65,.58,.55],.009,'482865','b74991'),
        ([.62,.64,.7,.68,.75,.73,.76,.75,.66,.59],.008,'271e50','743577'),
        ([.71,.76,.75,.79,.82,.79,.74,.68,.69],.005,'17163e','40315d'),
        ([.78,.8,.85,.87,.85,.84,.78,.75],.004,'0d1029','151530')]:
        h = ridge(pts, amp, 19)
        im = lerp(im,lerp(rgb(base),rgb(haze),sat((Y-h)*5.2)),sat((Y-h)*HEIGHT+.5))
    output(im,'dusk',1.65)


def dune():
    im=grad([(0,'c2afa2'),(.285,'f3dbc1'),(.46,'fff6da')])
    im=lerp(im,rgb('ffecd0'),sat(1.1-X)*.87)
    # Wind-blown sand crests lit from the left.
    shapes=[
        (.425,.026,14.3,.1, .008,.038, 'c69d82','ffebc5'),
        (.456,.041,11.7,2.6,.043,.079, '976552','f4c391'),
        (.568,.098,8.15,-1.84,.044,.17, '5e3731','efb073'),
        (.638,.142,6.42,1.31,-.148,.29, '402625','d2834c'),
        (.739,.197,5.72,3.48,-.003,.37, '26191b','df955c'),
        (.927,.248,5.34,-1.82,-.218,.63, '120f15','a45736')]
    for i,(h,a,f,phase,slant,depth,dark,lit) in enumerate(shapes):
        phase_x = X*f+phase
        edge=h + a*(np.sin(phase_x)+.14*np.cos(phase_x*2-.72*i)) + slant*(X-.5)
        dy=np.maximum(0,Y-edge)
        theta=phase_x+1.18*dy/depth+.3*np.sin(dy*10+i)+.22*np.cos(phase_x-1.2)
        light=sat(.5-np.cos(theta)*3.1)
        shade=np.exp(-1.1*dy/depth)
        value = (.06+.94*light)*shade
        value += np.exp(-dy*230)*.115 + .08*np.sin(theta*1.8)
        layer=lerp(rgb(dark),rgb(lit),sat(value))
        if i>=3:
            # Thin rippled marks, visible across the lit side only.
            field = 1970/(i-2)*(X+dy*.2+Y*.2+np.sin(6*X+10*Y)*.018)
            layer+=(np.sin(field)*light*2.7*shade)[...,None]
        im=lerp(im,layer,sat((Y-edge)*HEIGHT+.5))
    output(im,'dune',2.7)


if __name__=='__main__':
    for render in (ember, tide, dusk, dune):
        rng=np.random.default_rng(9)
        render()



