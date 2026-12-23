# rowl2

Yeni Rowl motoru (Rust) ve editörü (C#). Düzen: `docs/design/kod-duzeni.md`, iş planı: `docs/design/faz1-baslangic.md`.

New Rowl engine (Rust) and editor (C#).

Commit öncesi yerel kapı / local gate before a commit:

```bash
rowl2/check.sh
```

Push öncesi kendiliğinden koşması için klon başına bir kez / to run it before every push, once per clone:

```bash
git config core.hooksPath rowl2/hooks
```

Testlerin kendisini sınamak için / to check the tests themselves (`cargo install cargo-mutants`):

```bash
cd rowl2 && cargo mutants -p rowl-util -j 4 -o /tmp
```
