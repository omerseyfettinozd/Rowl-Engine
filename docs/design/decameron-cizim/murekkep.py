"""murekkep.py girdi çıktı [--boz 0..3] [--tohum n] [--esik e]
Grileri atar, yalnız mürekkep ve kâğıt bırakır. --boz yüz oranlarını yamultur (0 yok, 1 hafif, 2 belirgin); aynı tohum aynı sonucu verir."""
import argparse,numpy as np
from PIL import Image
from scipy import ndimage as nd
p=argparse.ArgumentParser(); p.add_argument("i");p.add_argument("o");p.add_argument("--boz",type=float,default=1);p.add_argument("--tohum",type=int,default=3);p.add_argument("--esik",type=float,default=0)
q=p.parse_args(); im=Image.open(q.i).convert("L"); k=3; im=im.resize((im.width*k,im.height*k),Image.LANCZOS)
a=np.asarray(im)/255.; r=np.random.default_rng(q.tohum); h,w=a.shape
def n(s):
    c=max(1,int(s/6)); g=nd.gaussian_filter(r.standard_normal((h//c+2,w//c+2)),s/c); g/=g.std()
    return nd.zoom(g,c,order=1)[:h,:w] if c>1 else g[:h,:w]
b=min(h,w)
y,x=np.mgrid[:h,:w].astype(float)
# iri dalga: göz, burun, çene yerinden kayar; ince dalga: kalem titrer
dy=n(b*.085)*b*.0085*q.boz+n(24)*2; dx=n(b*.085)*b*.0085*q.boz+n(24)*2
a=nd.map_coordinates(a,[y+dy,x+dx],order=1,mode="nearest")
t=np.clip(.30+.38*nd.gaussian_filter(a,k*7)+q.esik,.22,.62)   # yerel eşik: hem yüz hem gölge çizgisi yaşar
m=nd.gaussian_filter(a,.9)+n(1.4)*.04<t
Image.fromarray(np.where(m,12,252).astype("uint8")).resize((im.width*2//k,im.height*2//k),Image.LANCZOS).save(q.o)
