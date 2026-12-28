# Ween OS

Játékra szánt Linux, amely úgy néz ki és úgy viselkedik, ahogy szeretnéd: lehet Windows-szerű, GNOME-szerű, vagy a saját, senki máséra nem hasonlító Ween mód. Fedora 45 az alapja, a felülete a Rustban írt COSMIC, saját üveghatással, animációkkal, widgetekkel és beépített stúdióval.

![A Ween mód: minden app egyetlen körben, közepén a zenével](docs/desktop.jpg)

## Frissítés korábbi változatról

Az 1.4-es változat csomagfrissítés. Nyisd meg a **Ween Center → Frissítések** oldalt, keress frissítést, majd a telepítés után indítsd újra a gépet. A forráskód közzététele önmagában még nem frissíti a gépet. A [kiadási megjegyzések](docs/release.md) leírják az újdonságokat.

A **Ween Center → Háttérkép és hang** oldalon képet, videót vagy GIF-et választhatsz háttérnek, saját hanggal vagy zenével. A **Naptár** oldalon a Google Naptár köthető össze az asztallal.

A **Ween Center → Asztal** oldalon beállíthatod a GNOME-mód alsó képernyőszélről előcsúszó Liquid Glass dokkját. A **Kezdőlapon** választhatsz bejelentkezési profilképet. A Fortnite 209-es hibájához a **Játékok** oldalon találod az Epic Linux-szolgáltatásának telepítését és javítását. Az új Ween indítóképernyő felbontásváltáskor is középre rendezi az emblémát.

Ha a gép akadozik, az **Animációk → Kímélő mód** ideiglenesen leveszi a terhelés egy részét a grafikus vezérlőről. Terminálból ugyanezt a `ween effects low` kapcsolja be, a `ween effects restore` pedig visszatölti az előző értékeket.

## Linux-programok

A fogaskerék ikonú programfájlok (például a kicsomagolt mappák `bin` könyvtárában lévők) dupla kattintásra megnyílnak. Először választhatsz: **Futtatás most**, **Futtatás terminálban** vagy **Hozzáadás a menühöz**. Az első indítás után a dupla kattintás már kérdés nélkül elindítja a programot, amíg a fájl nem változik.

## Windows-programok

Dupla kattintás után az EXE-fájloknál választható a **Futtatás most**, a **Telepítés** és a **Hozzáadás a menühöz**. Az utóbbi az eredeti fájlra mutató parancsikont készít. A telepítőket MSI-formátumban is meg lehet nyitni. Csak megbízható programot indíts el, mert a saját fájljaidhoz is hozzáférhet.

A Wine környezete a `~/.local/share/ween/wine`, a Protoné továbbra is a `~/.local/share/ween/windows` mappa. Egy adott program telepítése és indítása során használd ugyanazt a motort. Az alkalmazásmenübe felvett parancsikon megjegyzi a választást. Egy parancsikon eltávolítása a Windows-program saját fájljait meghagyja.

## Kipróbálás virtuális gépben

1. A [kiadások](https://github.com/greggiee/weenos/releases/latest) közül töltsd le egy mappába az összes `WeenOS-…iso…` fájlt és a `start.sh`-t.
2. Indítsd el:

```bash
bash start.sh
```

A script összefűzi az ISO részeit, ellenőrzi a KVM-et, és elindítja a rendszert telepítés nélkül. A gépeden semmi sem változik, a virtuális lemez a `~/.local/share/ween-vm` mappába kerül. Ha a virtuális gépben telepíted, legközelebb már a telepített rendszer indul. Az ISO-t a `--live`, a tiszta kezdést a `--fresh` kapcsoló adja vissza. Teljes képernyőn indul, ablakra a Ctrl+Alt+F vált.

## Telepítés igazi gépre

1. Írd az ISO-t egy legalább 8 GB-os pendrive-ra (Fedora Media Writer, Ventoy vagy `dd`).
2. Indítsd róla a gépet. A Secure Boot bekapcsolva maradhat.
3. Próbáld ki, és ha tetszik, kattints a nyitólapon a **Ween OS telepítése** gombra.

**A „Teljes lemez felhasználása” mindent töröl a kiválasztott lemezről**, ezért előtte ments le mindent, ami fontos.

### A Fedora mellé, második lemezre, pendrive nélkül

Ha van a gépben egy második, nélkülözhető lemez, a Ween OS a futó Fedorából is feltelepíthető rá. A telepítő virtuális gépben fut, amely csak a kiválasztott lemezt látja, így a Fedora lemezéhez nem fér hozzá. A tároló `vm` mappájából indítsd, az ISO az `out` vagy a `vm` mappában legyen:

```bash
vm/dualboot.sh /dev/LEMEZ
```

A script a lemezen lévő fájlokat (legfeljebb 5 GB-ot) átmásolja a saját mappádba, és csak azután töröl, hogy beírtad a lemez nevét. A futó rendszer lemezét nem engedi kiválasztani. A végén a Fedora indítómenüjébe is bekerül a **Ween OS**; ha nem választasz, továbbra is a Fedora indul.

### Fedora lecserélése a saját fájlok megtartásával

Ha a gépen a Fedora szokásos felosztása van, a telepítő le tudja cserélni úgy, hogy a `/home` mappa megmarad:

1. A fontos fájlokat így is mentsd le egy másik lemezre.
2. Ha a Fedora más lemezt is magától csatol, az `/etc/fstab` fájlban tegyél `#` jelet annak a sora elé. Enélkül a telepítő nem kínálja fel a következő lehetőséget. A lemezen lévő adatokhoz ez nem nyúl.
3. A **Telepítési mód** oldalon csak a Fedora lemezét válaszd ki, majd **A Fedora újratelepítése** lehetőséget.
4. Ugyanazt a felhasználónevet add meg, mint eddig.

A fájlok és a programok beállításai megmaradnak, magukat a programokat viszont újra kell telepíteni.

## Mit tud?

| | |
| --- | --- |
| **Három fő mód** | **Windows:** tálca, Start menü a Super billentyűre, ikonok az asztalon. **GNOME:** felső sáv, a Super billentyűre pedig az összes ablak a helyére úszik, fölöttük a kereső, alattuk az alkalmazásaid. **Ween:** egyetlen kör a képernyő alján, amelyből minden app kinyílik. Van még hét további elrendezés, és utána minden sáv szabadon áthelyezhető. |
| **Ami éppen szól** | A Spotify, a böngésző vagy bármelyik lejátszó borítója és hangja ott él a tálcán, a Ween körben és a widgeten, vezérlőgombokkal. |
| **Widgetek** | Óra, időjárás, naptár, zene, táncoló hangsávok és gépterhelés az asztalon, két méretben, oda húzva, ahová szeretnéd. |
| **Felületek** | Folyékony üveg, tiszta üveg vagy teljesen sima felület. Az üveg fénytörése, pereme, színszóródása, telítettsége és szemcséje külön csúszkán állítható. |
| **Animációk** | Az ablakok dzsinnként folynak a dokkba, és ha bekapcsolod, zselésen hullámzanak húzás közben. A stílus és a sebesség választható, minden kikapcsolható. |
| **Témák** | Összehangolt színek, háttérképek, ikonok és saját egérmutatók, világos és sötét változatban. |
| **Ween Studio** | Felvétel és élő adás egy programban, lásd lentebb. |
| **Bármit megnyit** | Dupla kattintás egy `tar.gz`, `zip`, `deb`, `rpm`, `AppImage`, `flatpak` vagy `exe` fájlra: a rendszer megnézi, mi van benne, és egy gombbal telepíti. |
| **Ween Store** | A Flathub teljes kínálata: több ezer program és játék, kategóriákban, kereshetően. |
| **Ween Terminal** | Mozgó fények, sikló kurzor, szikrák. Mindegyik kikapcsolható. |
| **Billentyűk** | **Print Screen:** képernyőkép a Képek mappába és a vágólapra (Shifttel kijelölhető a terület). **F7 / F8:** 10 másodperc vissza vagy előre bármelyik lejátszóban, a YouTube-on is. **Ctrl+Shift+Esc:** feladatkezelő. |
| **Játékok** | Steam és GameMode előre telepítve. A rendszer észreveszi a teljes képernyős játékot, és addig neki adja a gépet: a processzor teljes sebességre vált, az asztal mozgó elemei szünetelnek. Az Epic Games Launchert a Ween Centerből lehet telepíteni. |
| **Illesztőprogramok** | AMD és Intel azonnal megy, ahogy a legtöbb Wi-Fi adapter is. Az NVIDIA zárt drivere egy kattintás a Ween Centerben. |
| **Prizma** | Ez az alapértelmezett böngésző. |
| **Frissítés** | A rendszer magától keresi az új változatot, szól, ha talált, és egy kattintással telepíti. Előtte elmenti a mostani állapotot, így egy rosszul sikerült frissítés a Ween Centerből vagy az indítómenüből visszavonható. |

![A Windows- és a GNOME-mód](docs/modes.jpg)

## Ween Studio

Az OBS-hez hasonló felvevő és streamelő program, a rendszer részeként. Átveszi a rendszer színeit, és elsőre is érthető.

![Ween Studio felvétel közben](docs/studio.jpg)

- **Jelenetek és források:** képernyő, ablak, kamera, kép, videó, szöveg, színes háttér, Twitch-csevegés. Mindegyik a képen húzható, méretezhető, kerekíthető, keretezhető és színezhető, a zöld háttér eltüntethető. Húzás közben a szélekhez és a középvonalhoz tapadnak, és nem lógnak ki a képből (a Shift elengedi őket).
- **Hangok:** a gép teljes hangja, mikrofonok, vagy egyetlen program hangja, külön hangerővel.
- **Felvétel** H.264, HEVC vagy AV1 formátumban, a videokártya kódolójával, akár külön hangsávokkal. Egyszerre készülhet mellé álló, 9:16-os változat is.
- **Élő adás** Twitchre, YouTube-ra, Kickre, Facebookra vagy saját szerverre, akár több helyre egyszerre. Ha megszakad a kapcsolat, magától visszatér.
- **Utolsó pillanatok megőrzése:** egy gombnyomással elmenti, ami az előbb történt.
- **Játék közben is, billentyűzetről:** Super+Alt+R felvétel, Super+Alt+C az utolsó pillanatok, Super+Alt+M mikrofon.

Az OBS-ből ezek hiányoznak: böngészőforrás, virtuális kamera, SRT, valamint a YouTube és a Kick csevegése. A Studio motorja a GStreamer, ahogy az OBS-é az FFmpeg.

## Amit érdemes tudni

- **Fortnite és más online játékok** esetén az indító működése önmagában nem igazolja, hogy a játék és a csalásvédelem is működik. Ezt a verziót Fortnite-tal nem teszteltük.
- **NVIDIA kártyával** a zárt drivert a gép saját kulcsa írja alá, amelyet az első újraindításkor jóvá kell hagyni (a jelszó `ween`). Hogy az Easy Anti-Cheat ezt minden esetben elfogadja-e, azt még senki sem próbálta ki Ween OS-en.
- A rendszert QEMU-ban teszteltük, a Studio motorját igazi AMD kártyán is. A Fedora lecserélését a Fedora felosztását utánzó virtuális gépen próbáltuk ki. Igazi gépre telepítve eddig egyetlen AMD-s gépen futott, két monitorral.

## Építés forrásból

Podman és nagyjából 40 GB szabad hely kell hozzá, rendszergazdai jog nem.

```bash
./build.sh
```

Az eredmény az `out/` mappába kerül. Egy-egy lépés külön is futtatható, például `./build.sh rpms image iso`.

| Mappa | Tartalom |
| --- | --- |
| `apps/ween` | Ween Center, az asztal (Ween kör, Start menü, widgetek), a telepítő és a Ween Studio (Rust) |
| `patches` | A COSMIC programjainak módosításai |
| `art` | Az ikonok, egérmutatók és háttérképek rajzolója |
| `os` | Csomagok, rendszerkép, ISO, frissítések |
| `vm` | A virtuális gépes indító |

### Kiadás a karbantartó gépéről

A kiadó a teljes forrásból a `./build.sh apps art rpms` és az `os/publish.sh v1.4.0` parancsokkal készíthet frissítést. Az előkészített helyi RPM-ekhez az `os/finish-update.sh` ellenőrzi a fájlokat és a GitHubon lévő forrásverziót, majd a meglévő kiadói kulccsal aláírja a csomagokat. A kiadási parancsokat csak a karbantartó futtatja.

## Licenc

GPL-3.0-only. A Fedora, a COSMIC és a többi csomag a saját licence szerint használható.
