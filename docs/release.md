## Ween OS 1.1

- Három fő mód: **Windows**, **GNOME** és a saját **Ween** kör, meg hét további elrendezés
- **Ween Studio:** felvétel, élő adás és csevegés az OBS mintájára, a rendszer színeiben
- Ami éppen szól, az látszik a tálcán, a Ween körben és widgeten is
- Widgetek, hullámzó ablakok, és üveg helyett sima felületek, ha úgy tetszik
- Teljes képernyős játék alatt a rendszer a játéknak adja a gépet
- Frissítés előtt mentett állapot, amelyre egy kattintással vissza lehet térni

A részletek a [README](https://github.com/greggiee/weenos/blob/ween-1.0/README.md)-ben vannak. A telepített 1.0 a Ween Center **Frissítések** oldaláról vált erre.

**Virtuális gépben:** töltsd le egy mappába az összes `WeenOS-…iso.part…` fájlt és a `start.sh`-t, majd:

```bash
bash start.sh
```

**Pendrive-hoz** előbb fűzd össze a részeket:

```bash
cat WeenOS-*.iso.part* > WeenOS.iso
```

```bash
sha256sum -c SHA256SUMS
```

Az `.rpm` fájlokat nem kell letölteni, azokat a telepített rendszerek frissítője használja.
