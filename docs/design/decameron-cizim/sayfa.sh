#!/usr/bin/env bash
# sayfa.sh <çıktı klasörü>: örnek manga sayfasını sıfırdan üretir. uret.sh ile çalıştır (kart serbest, boost kapalı, fan son hız).
# Sıra önemli: her resim bir öncekini kaynak alır. Tohumlar sabittir.
set -u
B="$(cd "$(dirname "$0")" && pwd)"; D="${1:?çıktı klasörü}"; mkdir -p "$D"; C="$B/ciz.sh"; EL="$B/kaynak"; PY="${PY:-python3}"

# y1: Pampinea'nın kemik yapısı: Dürer'in annesinden
ST="Copy the drawing hand and the brutal honesty of the reference: real bony anatomy, lumpy asymmetrical features, crooked nose, uneven eyes at different heights, hard scratchy pen strokes of very different thickness. Turn it into a black ink page of a dark medieval manga: thick nib contours, coarse slashing hatching across cheek, eye sockets and neck, pitch black brush shadows, no smooth shading, no grey. Tense, harsh, haunted. Medieval dress, 1348. One drawing, no text."
"$C" "$D/y1.png" 640 640 301 "$ST Subject: Pampinea, a woman of twenty-eight worn by plague and sleeplessness, long face, big hooked nose, sharp cheekbones, sunken dark-ringed eyes, cracked thin lips clenched, black mantle pulled over loose hair, three-quarter view." -r "$EL"/anne.png

# y3: Ciappelletto: grotesk başlardan
ST="Copy the drawing hand and the brutal honesty of the reference: real bony anatomy, lumpy asymmetrical features, crooked nose, uneven eyes at different heights, hard scratchy pen strokes of very different thickness. Turn it into a black ink page of a dark medieval manga: thick nib contours, coarse slashing hatching across cheek, eye sockets and neck, pitch black brush shadows, no smooth shading, no grey. Tense, harsh, haunted. Medieval dress, 1348. One drawing, no text."
"$C" "$D/y3.png" 640 640 303 "$ST Subject: Ciappelletto the dying notary, small, vain and vicious, linen cap, swollen forehead, hooked nose, toothless grin, one eye half shut, looks sideways from his pillow." -r "$EL"/yuz1.png

# y4: mezarcı: grotesk başlardan
ST="Copy the drawing hand and the brutal honesty of the reference: real bony anatomy, lumpy asymmetrical features, crooked nose, uneven eyes at different heights, hard scratchy pen strokes of very different thickness. Turn it into a black ink page of a dark medieval manga: thick nib contours, coarse slashing hatching across cheek, eye sockets and neck, pitch black brush shadows, no smooth shading, no grey. Tense, harsh, haunted. Medieval dress, 1348. One drawing, no text."
"$C" "$D/y4.png" 640 640 304 "$ST Subject: a gravedigger with broken nose and missing teeth laughs under a ragged hood, a rope over his shoulder, torch light from below." -r "$EL"/yuz2.png

# k2: kilise; Pampinea gençleşir (kaynak y1)
ST="Black ink page of a dark medieval manga, same scratchy nib and brush as the reference: contours of very different thickness, pitch black shadows, coarse slashing hatching only in the shadow side, large untouched white on the lit side of the face, no smooth shading, no grey. 1348, no buttons. One drawing, no text, no frame."
P="a young Florentine noblewoman of twenty-eight, clearly feminine, soft jaw and slender neck, no wrinkles; but not a beauty: long nose with a bump, wide mouth with a chapped lower lip, heavy tired eyelids of unequal height, dark rings, untidy thick eyebrows, wavy black hair escaping from a black veil"
"$C" "$D/k2.png" 1024 800 512 "$ST Subject: dark gothic church. In front at the left $P, leaning forward, speaking urgently, one hand pressed to her chest. Behind her two other young women in black veils listen: one stout with round cheeks, double chin, snub nose and thick brows; one thin with small eyes, freckles, crooked teeth and hair covered by the veil. Three different faces." -r "$D"/y1.png

# k6: SON kilise paneli (kaynak k2)
ST="Black ink page of a dark medieval manga, same scratchy nib and brush as the reference: contours of very different thickness, pitch black shadows, coarse slashing hatching gouged into cheeks and eye sockets, white paper on the lit side, no smooth shading, no grey. Harsh crooked asymmetrical faces. 1348, plain cloth held by cord, no buttons. One drawing, no text, no frame."
P="Pampinea, a young woman of twenty-eight, feminine but gaunt and plague-worn: long crooked nose with a bump, one eye lower than the other, sunken dark sockets, hollow cheeks, wide cracked mouth pulled to one side, small scar on the chin, matted black hair under a black veil"
O="Behind her two other young women in black veils: one stout with a swollen pockmarked face, squashed nose, one eye squinting, thick joined brows; one starved with protruding teeth, bulging eyes, freckles and a very long chin"
"$C" "$D/k6.png" 1024 800 604 "$ST Subject: dark gothic church. In front at the left $P, seen from the waist up with some space above her head, speaks urgently, bony hand pressed to her chest. $O." -r "$D"/k2.png

# p6: SON yakın plan (kaynak k2)
ST="Black ink page of a dark medieval manga, same scratchy nib and brush as the reference: contours of very different thickness, pitch black shadows, coarse slashing hatching gouged into cheeks and eye sockets, white paper on the lit side, no smooth shading, no grey. Harsh crooked asymmetrical faces. 1348, plain cloth held by cord, no buttons. One drawing, no text, no frame."
P="Pampinea, a young woman of twenty-eight, feminine but gaunt and plague-worn: long crooked nose with a bump, one eye lower than the other, sunken dark sockets, hollow cheeks, wide cracked mouth pulled to one side, small scar on the chin, matted black hair under a black veil"
O="Behind her two other young women in black veils: one stout with a swollen pockmarked face, squashed nose, one eye squinting, thick joined brows; one starved with protruding teeth, bulging eyes, freckles and a very long chin"
"$C" "$D/p6.png" 704 704 602 "$ST Subject: close-up, $P. She looks over her shoulder in dread. Tilted camera, black hatched background." -r "$D"/k2.png

# z5: itiraf (kaynak y3)
ST="Same drawing hand as the reference: black ink page of a dark medieval manga, hard scratchy nib strokes of very different thickness, coarse slashing hatching, pitch black brush shadows, no smooth shading, no grey, bony asymmetrical faces with crooked features. Medieval dress without buttons, 1348. One drawing, no text, no frame."
"$C" "$D/z5.png" 1024 800 403 "$ST Subject: only two people. The same grinning hook-nosed man in a linen cap as the reference lies in bed on a pillow under a rough blanket, one eye half shut, sly smile, candle light from below; an old bald friar with deep furrows and closed eyes bends over him from the right with folded hands." -r "$D"/y3.png

# z6: SON itiraf paneli (kaynak z5)
ST="Black ink page of a dark medieval manga, same scratchy nib and brush as the reference: contours of very different thickness, pitch black shadows, coarse slashing hatching gouged into cheeks and eye sockets, white paper on the lit side, no smooth shading, no grey. Harsh crooked asymmetrical faces. 1348, plain cloth held by cord, no buttons. One drawing, no text, no frame."
P="Pampinea, a young woman of twenty-eight, feminine but gaunt and plague-worn: long crooked nose with a bump, one eye lower than the other, sunken dark sockets, hollow cheeks, wide cracked mouth pulled to one side, small scar on the chin, matted black hair under a black veil"
O="Behind her two other young women in black veils: one stout with a swollen pockmarked face, squashed nose, one eye squinting, thick joined brows; one starved with protruding teeth, bulging eyes, freckles and a very long chin"
"$C" "$D/z6.png" 1024 800 605 "Change only the friar's clothes: a rough hooded monk's habit with a rope belt, no buttons. Make his face more crooked, with deeper gouged furrows and a bent nose. Keep everything else identical." -r "$D"/z5.png

# z1: SON cenaze paneli (kaynak y4)
ST="Same drawing hand as the reference: black ink page of a dark medieval manga, hard scratchy nib strokes of very different thickness, coarse slashing hatching, pitch black brush shadows, no smooth shading, no grey, bony asymmetrical faces with crooked features. Medieval dress without buttons, 1348. One drawing, no text, no frame."
"$C" "$D/z1.png" 1408 704 404 "$ST Subject: three brutal gravediggers with broken noses and ragged hoods, one laughing, march toward us through a black stone archway carrying on their shoulders a wooden bier with a corpse wrapped in white cloth, one dead foot sticks out. At the right against a rough stone wall haggard mourners in black mantles, each face different, shrink back. Low tilted camera, long black shadows." -r "$D"/y4.png

# z2: SON karga paneli (kaynaksız)
ST="Original ink page art from a dark medieval seinen epic, G-pen and brush on paper, pure black and white. Extremely fine dense cross-hatching that follows the form of heavy cloth, stone and wood, every fold carved with hundreds of thin pen strokes, deep brush blacks, sharp white highlights, strong side light, heavy gothic weight and grim atmosphere. Faces stay clean and bright with only a few confident lines, so they glow against the dense dark surroundings. Ordinary weathered living people, not pretty, each with a different nose, jaw and age; nobody looks at the viewer. Italy 1348, medieval dress only. No text, no frame, one single drawing."
"$C" "$D/z2.png" 960 1184 112 "$ST Subject: close to the ground, a huge ragged crow perches on the chest of a dead man lying on his back on stone steps, his arm hangs down limp over the step toward us, fingers curled, wrist slack. Behind, colossal medieval stone towers rise and lean into a bright white sky with a few circling birds."

# mürekkep: grileri at, yüzü yamult
for x in k6 p6 z6 z1; do "$PY" "$B/murekkep.py" "$D/$x.png" "$D/$x-m.png" --boz 1.5 & done
"$PY" "$B/murekkep.py" "$D/z2.png" "$D/z2-m.png" --boz 0 & wait
"$PY" "$B/panel.py" "$D" "$D/sayfa.jpg"
