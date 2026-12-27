## Ween OS 1.3.0

A Ween Center **Frissítések** oldalán válaszd a **Frissítések keresése**, majd a **Minden frissítése** gombot. A frissítés az indítóképernyőt is előkészíti, így néhány percig tarthat. Várd meg a végét, majd indítsd újra a gépet.

### Asztal és profilkép

- **Ween Center → Asztal → GNOME · Liquid Glass dokk**. Vidd az egeret a képernyő aljára, és előcsúszik a dokk. A kapcsoló állapotát a rendszer megjegyzi. A szokásos GNOME-elrendezésnél a frissítés bekapcsolja, az egyedileg összeállított panelsort meghagyja.
- **Ween Center → Kezdőlap → Profilkép kiválasztása**. A rendszer a kép közepét vágja körbe. A bejelentkezésnél és a zárolás feloldásakor is a fiókképet használja. A támogatott formátumok PNG, JPEG és WebP, a felső határ 24 MiB. A kép eltávolítása az eredeti fájlt érintetlenül hagyja.

### Fortnite és Easy Anti-Cheat

A 209-es hiba szövege „Easy Anti-Cheat service required”. A Ween Center mostantól a Linux-szolgáltatás fogadócsatornáját is ellenőrzi. Ez a játék bezárása után is aktív maradhat.

1. Zárd be a Fortnite-ot és az Epic Games Launchert.
2. A **Ween Center → Játékok** oldalon válaszd az **Easy Anti-Cheat telepítése vagy javítása** gombot.
3. Ha jóváhagyod, a Ween OS az Epic kiszolgálójáról HTTPS-en letölti az [Easy Anti-Cheat linuxos telepítőjét](https://www.easy.ac/support/articles#linux-setup), és rendszergazdai jogosultsággal futtatja. Ez külön választható lépés. A rendszerfrissítés önmagában nem telepíti az EAC-t.
4. A sikeres telepítés után nyisd meg újra az Epicet és a játékot. Ha a 209-es hiba megmarad, ellenőrizd a szolgáltatást a `systemctl status easyanticheat_eos.socket` paranccsal.

A helyi ellenőrzés a gépet és a szolgáltatást vizsgálja. Az [Epic Linux-bétájában](https://onlineservices.epicgames.com/news/eac-linux-v2-brings-fortnite-to-linux-in-beta) a tényleges játékhoz az Epic ellenőrzésén is át kell menni. Az 1.3.0-t élő Fortnite-meccsben még nem teszteltük.

### Indítás

- A helyi bejelentkezés párhuzamosan indulhat a hálózattal. A távoli fájlrendszereket és a felhasználói könyvtárat továbbra is megvárja.
- A Ween indítóképernyő az aktuális kijelzőmérethez igazítja az emblémát és a mozgó fénycsíkot. Ha saját Plymouth-témát állítottál be, az marad aktív. Ha az új indítókép elkészítése sikertelen, megmarad az előző. A létrehozást a `sudo /usr/libexec/ween/boot-theme` paranccsal ismételheted meg.
- Ha indításkor sokáig vársz, a `journalctl -b -k -g 'not accepting address|unable to enumerate'` paranccsal kereshetsz USB-hibát. Először próbáld ki a gépet a felesleges USB-eszközök nélkül. A rendszerindítás előtti firmware-ellenőrzés idejét a Ween OS nem tudja lerövidíteni.
- Visszatérő USB-hiba esetén a **Ween Center → Illesztőprogramok → Gyorsabb USB-indítás kipróbálása** kihagyja az alternatív USB-felismerési eljárást a korai indítás során. A funkció alapból ki van kapcsolva. Csak a jelenlegi alapértelmezett kernel bejegyzését módosítja, és csak belső meghajtón, másik indítási lehetőség mellett érhető el. Egyes billentyűzetek vagy meghajtók így kimaradhatnak a korai felismerésből. Újraindítás után ugyanitt a **Normál USB-indítás visszaállítása** gombbal vonhatod vissza. Ha kell, válassz másik kernelt az indítómenüben. A normál felismerés a rendszer elindulása után visszakapcsol a később csatlakoztatott eszközökhöz.
