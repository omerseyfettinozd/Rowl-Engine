#!/usr/bin/env python3
# JSON satırlarını okunur tabloya çevirir. Kullanım: scripts/tablo.py sonuç.json
import json,sys
R=json.load(open(sys.argv[1])); K=list(dict.fromkeys(k for r in R for k in r))
print(' | '.join(K))
for r in R: print(' | '.join(str(r.get(k,'')) for k in K))
