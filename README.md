# Ween OS

Játékra szánt, folyékony üveg külsejű Linux, amelyet Windowsról és macOS-ről jövet is azonnal ismerősnek érzel. Fedora 45 az alapja, a felülete a Rustban írt COSMIC, saját üveghatással, animációkkal és beállítóközponttal.

![A Ween OS asztala](docs/desktop.jpg)

## Kipróbálás virtuális gépben

1. A [kiadások](https://github.com/greggiee/weenos/releases/latest) közül töltsd le egy mappába az összes `WeenOS-…iso…` fájlt és a `start.sh`-t.
2. Indítsd el:

```bash
bash start.sh
```

A script összefűzi az ISO részeit, ellenőrzi a KVM-et, és elindítja a rendszert telepítés nélkül. A gépeden semmi sem változik, a virtuális lemez a `~/.local/share/ween-vm` mappába kerül. Ha a virtuális gépben telepíted, legközelebb már a telepített rendszer indul. Az ISO-t a `--live`, a tiszta kezdést a `--fresh` kapcsoló adja vissza.

## Telepítés igazi gépre

1. Írd az ISO-t egy legalább 8 GB-os pendrive-ra (Fedora Media Writer, Ventoy vagy `dd`).
2. Indítsd róla a gépet. A Secure Boot bekapcsolva maradhat.
3. Próbáld ki, és ha tetszik, kattints a **Ween OS telepítése** ikonra.

**A telepítő törli a kiválasztott lemezt**, ezért előtte ments le mindent, ami fontos.

## Mit tud?

| | |
| --- | --- |
| **Folyékony üveg** | A felületek megtörik, elmossák és színeikre bontják a mögöttük lévő képet. A fénytörés, a perem, a színszóródás, a telítettség és a szemcse külön csúszkán állítható. |
| **Animációk** | Az ablakok dzsinnként folynak a dokkba, és többféle módon jelennek meg és tűnnek el. A stílus és a sebesség választható. |
| **Elrendezések** | Nyolc kész elrendezés, köztük Mac-, Windows- és konzolszerű. Utána minden sáv szabadon áthelyezhető. |
| **Témák** | Összehangolt színek, háttérképek, ikonok és saját egérmutatók, világos és sötét változatban. |
| **Bármit megnyit** | Dupla kattintás egy `tar.gz`, `zip`, `deb`, `rpm`, `AppImage`, `flatpak` vagy `exe` fájlra: a rendszer megnézi, mi van benne, és egy gombbal telepíti. |
| **Ween Store** | A Flathub teljes kínálata: több ezer program és játék, kategóriákban, kereshetően. |
| **Ween Terminal** | Mozgó fények, sikló kurzor, szikrák. Mindegyik kikapcsolható. |
| **Játékok** | Steam és GameMode előre telepítve. Az Epic Games Launchert (Fortnite) a Ween Center tölti le az Epictől. |
| **Illesztőprogramok** | AMD és Intel azonnal megy. Az NVIDIA zárt drivere egy kattintás a Ween Centerben. |
| **Prizma** | Ez az alapértelmezett böngésző. |
| **Frissítés** | A rendszer magától keresi az új változatot, szól, ha talált, és egy kattintással telepíti. |

![Elrendezések és témák](docs/layouts.jpg)

## Amit érdemes tudni

- **Fortnite virtuális gépben nem indul**, mert az Easy Anti-Cheat nem engedi. Igazi gépen a Fedora aláírt kernele fut, az Epic által kért beállításokkal.
- **NVIDIA kártyával** a zárt drivert a gép saját kulcsa írja alá, amelyet az első újraindításkor jóvá kell hagyni (a jelszó `ween`). Hogy az Easy Anti-Cheat ezt minden esetben elfogadja-e, azt még senki sem próbálta ki Ween OS-en.
- Az első kiadást QEMU-ban teszteltük, igazi gépen még nem.

## Építés forrásból

Podman és nagyjából 40 GB szabad hely kell hozzá, rendszergazdai jog nem.

```bash
./build.sh
```

Az eredmény az `out/` mappába kerül. Egy-egy lépés külön is futtatható, például `./build.sh rpms image iso`.

| Mappa | Tartalom |
| --- | --- |
| `apps/ween` | Ween Center, a telepítő és az illesztőprogram-kezelő (Rust) |
| `patches` | A COSMIC programjainak módosításai |
| `art` | Az ikonok, egérmutatók és háttérképek rajzolója |
| `os` | Csomagok, rendszerkép, ISO, frissítések |
| `vm` | A virtuális gépes indító |

A javításokat két parancs küldi ki, és minden telepített Ween OS magától megtalálja őket:

```bash
./build.sh rpms
```

```bash
os/publish.sh v1.0.0
```

## Licenc

GPL-3.0-only. A Fedora, a COSMIC és a többi csomag a saját licence szerint használható.
