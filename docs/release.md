## Ween OS 1.0

A teljes, telepíthető rendszer. A leírás a [README](https://github.com/greggiee/weenos/blob/ween-1.0/README.md)-ben van.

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
