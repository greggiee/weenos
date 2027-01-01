## Ween OS 1.4.2

### Ween Studio

- **Nem ugrál többé az élő kép:** a Studióban a kép minden képkockánál eltűnhetett egy pillanatra. Most az előző kép marad kint, amíg az új el nem készül. A felvételeket ez a hiba nem érintette.
- **Mi hallatsszon?** Új beállítás a képernyő vagy ablak forrásnál és a **Hangok** oldalon: az egész gép, csak a felvett ablak, csak a kiválasztott programok, vagy semmi. A mikrofon ettől független.
- A „Csak a felvett ablak” a program minden ablakának hangját jelenti, így például egy böngésző összes lapja hallatszik. Ehhez képnek egy ablakot kell választani, nem a teljes képernyőt.

A frissítés után jelentkezz ki és be, vagy indítsd újra a gépet.

## Az 1.4.1 javításai

Az 1.4.0 hibáinak javítása. **Aki az 1.4.0-t telepítette, mindenképpen frissítsen.**

- **Lefagyás:** ablak húzása közben az egész asztal megállhatott, mert a rajzoló szál és az egérkezelés egymásra várt. Ez megszűnt.
- **Két videokártya:** a másik kártyára kötött monitoron vastag, fehér keret jelenhetett meg az ablakok körül. Kijavítva.
- **Bejelentkezés:** a bejelentkező képernyő az átváltáskor már nem terheli fölöslegesen a gépet.

### Frissítés lefagyó asztalról

Ne az asztalról frissíts, nehogy félbeszakadjon. A bejelentkező képernyőn nyomd meg a **Ctrl+Alt+F3** billentyűket, jelentkezz be a neveddel és a jelszavaddal, majd írd be:

```
sudo dnf upgrade --refresh ween-os cosmic-comp
```

Ha elkészült, a `sudo reboot` paranccsal indítsd újra a gépet.

Ha az asztal rendben működik, a Ween Center **Frissítések** oldala is megfelel: **Frissítések keresése**, **Minden frissítése**, majd újraindítás.

## Az 1.4.0 újdonságai

### Élő háttérkép és az asztal hangja

- **Ween Center → Háttérkép és hang**: kép, videó (mp4, mkv, webm…) vagy GIF is lehet a háttér, illetve egy mappa váltakozó képei.
- Behozáskor a film a monitor méretére és a választott képkockaszámra (24, 30 vagy 60) alakul át. Lejátszáskor a videokártya bontja ki, a kép másolás nélkül kerül a képernyőre. AMD és Intel kártyán ez hardveresen megy, máshol a processzor végzi.
- Játék közben, teljes méretű ablak mögött, kikapcsolt képernyőnél és akkumulátoron a film megáll. Kérhető, hogy bármilyen ablak mögött pihenjen.
- Az asztalon szólhat a film saját hangja vagy a saját zenéd (mp3, flac, ogg…), folyamatosan ismételve. Alapból elhalkul, amint ablakot használsz, vagy más lejátszó szól.

### Folyékony üveg és animációk

- A Ween mód menüje a cseppből nő ki, és abba folyik vissza. Az üvegen hullám fut végig kattintáskor, a peremén fény követi az egeret.
- Új ablakhatások: Folyékony, Fodrozódás, Örvény, Átfordulás, kicsinyítéshez Lefolyás. Az **Animációk** oldal hangulatgombjai egyszerre állítanak be mindent.
- A menü és a csepp rajzolását a videokártya végzi, a monitor saját frissítésével.
- **Asztal → Letálcázott ablakok az alkalmazások mellett**: kikapcsolva a kicsinyített ablakok nem foglalnak helyet a dokk végén.
- A GNOME-áttekintésben a kicsinyített ablakok is megjelennek, a dokkja pedig jelöli a futó programokat.

### Naptár, jegyzet, aktív sarok

- **Ween Center → Naptár**: a Google Naptár az iCal formátumú titkos címével köthető össze. Csak olvas, a jelszavadat nem kéri. Az események az asztalra tehetők, és kezdés előtt értesítés jön. Outlook-, iCloud- és Nextcloud-címmel is működik.
- Új widgetek: Következő események, Jegyzet.
- **Asztal → Aktív sarok**: a bal felső sarok megnyitja a menüt vagy az áttekintést.

### Programok indítása

- A fogaskerék ikonú Linux-programok dupla kattintásra indulnak. Az első alkalommal a rendszer megkérdezi, mit tegyen velük.

### Indítás

- Az indítóképernyő megvárja a videokártya meghajtóját, így nem jelenik meg a szürke képernyő a három ponttal.
- Ha egy hibás USB-eszköz tartja fel az indulást, a rendszer ezt felismeri, és a következő indításkor kihagyja a lassú második próbálkozást. A döntést az **Illesztőprogramok** oldalon bármikor megváltoztathatod.
- Kikerült a Wi-Fi-csatlakozást késleltető címcsere.
