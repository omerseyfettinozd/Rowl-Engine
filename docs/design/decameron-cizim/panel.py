"""panel.py <klasör> <çıktı.jpg>: mürekkepli panelleri eğik oluklu bir manga sayfasına dizer (1920x1080). Düzen P listesinde."""
import sys
from PIL import Image, ImageDraw, ImageOps
K=sys.argv[1]+"/"; W,H=1920,1080; z=2
P=[("z1-m",[(24,24),(1230,24),(1170,540),(24,580)]),("z2-m",[(1254,24),(1896,24),(1896,640),(1182,560)]),
   ("k6-m",[(24,604),(905,574),(850,1056),(24,1056)]),("p6-m",[(929,573),(1385,602),(1385,1056),(874,1056)]),("z6-m",[(1409,605),(1896,664),(1896,1056),(1409,1056)])]
s=Image.new("L",(W*z,H*z),252)
for n,p in P:
    p=[(x*z,y*z) for x,y in p]; X=[a for a,_ in p];Y=[b for _,b in p]; w,h=max(X)-min(X),max(Y)-min(Y)
    im=Image.open(K+n+".png").convert("L"); g=im.size; c=.095 if n in("k6-m","p6-m") else .035; im=im.crop((g[0]*c,g[1]*c,g[0]*(1-c),g[1]*(1-c)))
    im=ImageOps.fit(im,(w,h),centering=(.5,.35)); m=Image.new("L",(W*z,H*z),0); ImageDraw.Draw(m).polygon(p,fill=255)
    t=Image.new("L",s.size,252); t.paste(im,(min(X),min(Y))); s.paste(t,(0,0),m); ImageDraw.Draw(s).line(p+[p[0],p[1]],fill=8,width=5*z,joint="curve")
s.resize((W,H),Image.LANCZOS).save(sys.argv[2],quality=93)
