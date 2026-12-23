#!/usr/bin/env python3
# Çözücü başına ayrı koşulan ses sonuçlarını tek dosyada toplar (Vorbis satırları yalnız ilk koşudan).
import json,sys
on,cikti=sys.argv[1:]; r=[]
for i,n in enumerate("libopus opus-rs rusty-opus opus1 ruopus".split()):
    r+=[x for x in json.load(open(f"gen/{on}{n}.json")) if i==0 or not x["dosya"].endswith(".ogg")]
r.sort(key=lambda x:x["dosya"]); open(cikti,"w").write("[\n"+",\n".join(json.dumps(x,ensure_ascii=False) for x in r)+"\n]\n")
