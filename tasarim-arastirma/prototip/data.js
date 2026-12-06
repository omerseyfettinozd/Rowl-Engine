/* Örnek proje: "Fener Kulesi". Prototip içindir; içerik özgün.
   İfadeler, animasyonlar, sahne nesneleri ve klasörler yazar tanımlıdır; buradakiler yalnız örnek. */
window.SEED = {
  project: { name: 'Fener Kulesi' },
  chapters: [
    { id: 'c1', name: 'Fener', scenes: ['s1', 's2', 's3', 's4', 's7'] },
    { id: 'c2', name: 'Kıyı kasabası', scenes: ['s5', 's6'] },
  ],
  start: 's1',
  characters: {
    nuri: {
      name: 'Nuri', role: 'fener bekçisi',
      exprs: [
        { id: 'sakin', name: 'Sakin', art: 'sakin', group: 'Temel' },
        { id: 'endiseli', name: 'Endişeli', art: 'endiseli', group: 'Temel' },
        { id: 'kizgin', name: 'Kızgın', art: 'kizgin', group: 'Temel' },
        { id: 'gulen', name: 'Gülen', art: 'gulen', group: 'Temel' },
      ],
      anims: [
        { id: 'k1', name: 'Göz kırpma', when: 'rastgele', min: 3, max: 5, fps: 12, len: 4, loop: false, tracks: [
          { id: 't1', t: 'kare', name: 'Yüz', keys: [{ f: 0, src: 'ifade' }, { f: 1, src: 'kirp' }, { f: 3, src: 'ifade' }] }] },
        { id: 'k2', name: 'Konuşma', when: 'konusurken', fps: 10, len: 8, loop: true, tracks: [
          { id: 't2', t: 'kare', name: 'Ağız', keys: [{ f: 0, src: 'ifade' }, { f: 1, src: 'agiz1' }, { f: 2, src: 'agiz2' }, { f: 4, src: 'agiz1' }, { f: 5, src: 'ifade' }, { f: 6, src: 'agiz2' }] }] },
        { id: 'k3', name: 'Nefes', when: 'bosta', fps: 24, len: 96, loop: true, tracks: [
          { id: 't3', t: 'olcek', name: 'Ölçek', keys: [{ f: 0, v: 100 }, { f: 48, v: 101.2 }, { f: 96, v: 100 }] }] },
        { id: 'k4', name: 'Başını sallar', when: 'elle', fps: 24, len: 24, loop: false, tracks: [
          { id: 't4', t: 'donus', name: 'Döndürme', keys: [{ f: 0, v: 0 }, { f: 6, v: -3 }, { f: 12, v: 3 }, { f: 18, v: -1.5 }, { f: 24, v: 0 }] },
          { id: 't5', t: 'ses', name: 'Ses', keys: [{ f: 2, v: 'hirka-hisirti.ogg' }] }] },
      ],
    },
    deniz: { name: 'Deniz', role: 'oyuncu', exprs: [], anims: [], missing: true },
  },
  vars: [
    { id: 'fener', name: 'Fener yandı', v: false },
    { id: 'cesaret', name: 'Cesaret', v: 1 },
    { id: 'merak', name: 'Merak', v: 0 },
    { id: 'guven', name: "Nuri'ye güven", v: 2 },
  ],
  scenes: {
    s1: { title: 'Fırtına Gecesi', bg: 'cliff', music: 'deniz-gece.ogg', x: 60, y: 120, blocks: [
      { id: 'b1', t: 'narr', text: 'Rüzgâr pencereleri zorluyor. Aşağıda dalgalar kayalara vuruyor.' },
      { id: 'b2', t: 'line', who: 'nuri', face: 'endiseli', pos: 'orta', text: 'Fırtına yaklaşıyor evlat. Kırk yıldır bu feneri yakarım, ama bu gece lamba titriyor.' },
      { id: 'b3', t: 'line', who: 'nuri', face: 'endiseli', pos: 'orta', text: 'Ne yapalım?' },
      { id: 'b4', t: 'choice', options: [
        { text: 'Kuleye çık, lambaya bak', to: 's2', set: { cesaret: 1 } },
        { text: 'Limana in, haber al', to: 's3', set: { merak: 1 } },
      ] },
    ], objs: [
      { id: 'o1', name: 'Arka plan', x: 50, y: 50, w: 100, lock: true, comps: [{ t: 'resim', bg: true }] },
      { id: 'o2', name: 'Atmosfer', x: 50, y: 50, w: 20, comps: [] },
      { id: 'o3', name: 'Yağmur sesi', parent: 'o2', x: 50, y: 50, w: 10, comps: [{ t: 'ses', asset: 'a8', loop: true, vol: 60 }] },
      { id: 'o4', name: 'Dalga sesi', parent: 'o2', x: 50, y: 50, w: 10, comps: [{ t: 'ses', asset: 'a9', loop: true, vol: 40 }] },
      { id: 'o5', name: 'Nuri', x: 50, y: 100, w: 30, comps: [{ t: 'karakter', char: 'nuri' }] },
      { id: 'o6', name: 'Bölüm adı', x: 50, y: 14, w: 40, hidden: true, comps: [{ t: 'metin', text: 'I. Fener', size: 6 }] },
      { id: 'o7', name: 'Konuşma kutusu', x: 50, y: 84, w: 92, lock: true, comps: [{ t: 'kutu' }] },
    ] },
    s2: { title: 'Lamba Odası', bg: 'cliff', x: 420, y: 40, blocks: [
      { id: 'b5', t: 'narr', text: 'Döner merdivenin sonunda rüzgâr ıslık çalıyor.' },
      { id: 'b6', t: 'line', who: 'nuri', face: 'endiseli', pos: 'sol', text: 'Merdivenin sonunda cam kırıkları var. Biri lambaya bizden önce ulaşmış.' },
      { id: 'b7', t: 'choice', options: [
        { text: 'Camları topla, iz ara', to: 's7', set: { merak: 1 } },
        { text: 'Lambayı hemen yak', to: 's7', set: { fener: true, guven: 1 } },
      ] },
    ] },
    s3: { title: 'Liman', bg: 'town', x: 420, y: 330, blocks: [
      { id: 'b8', t: 'narr', text: 'İskelede kimse yok. Teknelerin halatları gıcırdıyor.' },
      { id: 'b9', t: 'line', who: 'nuri', face: 'kizgin', pos: 'sag', anim: 'k4', text: 'Bu havada liman boş kalmaz. Herkes nereye gitti?' },
      { id: 'b10', t: 'jump', to: 's7' },
    ] },
    s7: { title: 'Sabaha Karşı', bg: 'cliff', x: 790, y: 180, blocks: [
      { id: 'b11', t: 'narr', text: 'Rüzgâr diniyor. Denizin üstünde ince bir aydınlık beliriyor.' },
      { id: 'b12', t: 'line', who: 'nuri', face: 'gulen', pos: 'orta', text: 'Gece bitti evlat. Fener de biz de ayaktayız.' },
      { id: 'b16', t: 'jump', to: 's5' },
    ] },
    s4: { title: 'Fırtına dinince', bg: 'hills', x: 790, y: 470, blocks: [
      { id: 'b13', t: 'line', who: 'nuri', face: 'sakin', pos: 'orta', text: 'Vadiden sis kalkıyor.' },
    ] },
    s5: { title: 'Pazar yeri', bg: 'town', x: 1150, y: 180, blocks: [{ id: 'b14', t: 'narr', text: 'Aşağıda kasabada sabah pazarı kuruluyor. Herkes geceyi konuşuyor.' }, { id: 'b17', t: 'jump', to: 's6' }] },
    s6: { title: 'Balıkçının evi', bg: 'town', x: 1510, y: 200, blocks: [{ id: 'b15', t: 'narr', text: 'Balıkçının kapısında ağlar kuruyor. İçeriden tanıdık bir ses geliyor.' }] },
  },
  folders: { proje: ['Fener', 'Kıyı kasabası'], genel: ['Arka planlar', 'Sesler', 'Yazı tipleri'] },
  assets: [
    { id: 'a1', name: 'fener-gece.png', kind: 'bg', art: 'cliff', meta: 'Arka plan, 1920×1080', size: '1,2 MB, PNG', mobile: 'WebP, 310 KB', tags: ['gece', 'fırtına', 'dış mekân'], scope: 'proje', folder: 'Fener' },
    { id: 'a2', name: 'kasaba-aksam.png', kind: 'bg', art: 'town', meta: 'Arka plan, 1920×1080', size: '980 KB, PNG', mobile: 'WebP, 240 KB', tags: ['kasaba', 'akşam'], scope: 'proje', folder: 'Kıyı kasabası' },
    { id: 'a3', name: 'vadi-sis.png', kind: 'bg', art: 'hills', meta: 'Arka plan, 2560×1440', size: '2,1 MB, PNG', mobile: 'WebP, 420 KB', tags: ['sis'], scope: 'proje', folder: 'Fener' },
    { id: 'a4', name: 'Nuri', kind: 'char', char: 'nuri', meta: 'Karakter, 4 ifade, 4 animasyon', scope: 'proje', folder: 'Fener' },
    { id: 'a5', name: 'Deniz', kind: 'char', char: 'deniz', meta: 'Karakter, ifade yok', missing: true, scope: 'proje', folder: 'Fener' },
    { id: 'a7', name: 'deniz-gece.ogg', kind: 'music', meta: 'Müzik, 2:41, döngü', seed: 3, scope: 'proje', folder: 'Fener' },
    { id: 'a8', name: 'yagmur-cam.ogg', kind: 'sound', meta: 'Ses, 0:12', seed: 9, scope: 'proje', folder: 'Fener' },
    { id: 'a9', name: 'dalga-kaya.ogg', kind: 'sound', meta: 'Ses, 0:08', seed: 21, scope: 'proje', folder: 'Kıyı kasabası' },
    { id: 'g1', name: 'gece-gokyuzu.png', kind: 'bg', art: 'cliff_dry', meta: 'Arka plan, 1920×1080', size: '860 KB, PNG', tags: ['gece', 'gökyüzü'], scope: 'genel', folder: 'Arka planlar' },
    { id: 'g2', name: 'sisli-tepeler.png', kind: 'bg', art: 'hills', meta: 'Arka plan, 1920×1080', size: '1,4 MB, PNG', tags: ['sis', 'doğa'], scope: 'genel', folder: 'Arka planlar' },
    { id: 'g3', name: 'kapi-gicirti.ogg', kind: 'sound', meta: 'Ses, 0:02', seed: 31, scope: 'genel', folder: 'Sesler' },
    { id: 'g4', name: 'hirka-hisirti.ogg', kind: 'sound', meta: 'Ses, 0:01', seed: 14, scope: 'genel', folder: 'Sesler' },
    { id: 'g5', name: 'menu-tik.ogg', kind: 'sound', meta: 'Arayüz sesi, 0:00', seed: 7, scope: 'genel', folder: 'Sesler' },
    { id: 'a10', name: 'Literata', kind: 'font', meta: 'Yazı tipi, hikâye metni', scope: 'genel', folder: 'Yazı tipleri' },
    { id: 'g6', name: 'Inter', kind: 'font', meta: 'Yazı tipi, arayüz', scope: 'genel', folder: 'Yazı tipleri' },
  ],
};
