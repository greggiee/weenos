# Ween OS · Borealis

Fedora 45-re épülő, játékra szánt kísérleti rendszer x86-64 gépekhez. A Ween Store, a beállítások, az Orbit Rush, az értesítések és a Live grafikus környezet Rustban készültek. Az alap a Fedora Linux kernelével és csomagjaival működik.

![Ween Store a QEMU virtuális gépben](docs/Ween-Store.png)

## Egérjavítás a 0.1.1-es verzióban

A Live környezet futás közben is felismeri a későn csatlakozó vagy újracsatlakoztatott mutatóeszközöket. A QEMU alapértelmezett eszköze VirtIO tablet. Ha másik módra van szükséged, az új csomagban használhatod a `bash Live.sh --ps2` vagy a `bash Live.sh --usb` parancsot. A régi példányt előbb állítsd le az F8, majd az Enter megnyomásával. A profil megmarad.

## Kétféle próba

| | Live | Desktop |
| --- | --- | --- |
| Indítás | Önálló ISO, BIOS vagy UEFI | Fedora Everything 45 netinstall + Ween kiegészítő lemez |
| Felület | Rust, Cairo és DRM/KMS | GNOME Wayland, Dash to Dock, natív Rust Store |
| Játék | Beépített Orbit Rush | GameMode, Gamescope, MangoHud, Mesa, Vulkan és telepíthető kliensek |
| Fiók | Jelszó nélküli vendégprofil | Fedora-fiókok, GDM, képernyőzár |
| Kapcsolat | Offline, opcionális perzisztens lemez | Hálózati telepítés, Flatpak és Fedora-frissítések |
| Állapot | QEMU-ban indítva és tesztelve | A csomag és a telepítési profil elkészült, a teljes telepítés ellenőrzésre vár |

**Ha a kész VM-csomagot használod**, csomagold ki, majd a WeenOS mappában futtasd a `bash Live.sh` parancsot. A [magyar útmutató](docs/INDITAS.txt) tartalmazza a gyorsbillentyűket és a külön telepíthető Desktop indítását is. A GitHub forrásarchívum a képépítő szkripteket tartalmazza.

**Próbáld ki** az F5 menüben a nyolc színt, a lebegő dokkot, a tálcát és az oldalsávot. A kurzorméret, az áttetszőség, a mozgás, a terminálbetű és a profil felhasználónként menthető. A fő menüpontok nyolc nyelven érhetők el. Egyes részletes leírások magyarul és angolul készültek. A teljes rendszer nyelvét a GNOME nyelvi beállításaiban választhatod ki. A háttér elmosása a Ween felületen a mellékelt háttérképből készül. Külső alkalmazások megjelenését az adott program és a GNOME témája határozza meg.

## Építés a forrásból

A referencia-környezet Fedora Workstation 45 x86-64, a telepített kernellel és a hozzá tartozó Bochs DRM modullal. A Live építés helyi, megbízható Fedora rendszerfájlokat használ. A csomaglistát a `vm/build.sh` határozza meg. A kész képben a `/usr/share/ween/packages.txt` tartalmazza az eredeti Fedora-csomagok és forrás-RPM-ek nevét. A kernel és a rendszerkönyvtárak saját licencei érvényesek.

```bash
sudo dnf install rust cargo gcc make cairo libdrm sdl2-compat rsms-inter-fonts \
  liberation-mono-fonts grub2-tools grub2-pc-modules grub2-efi-x64-modules \
  genisoimage mtools dosfstools cpio zstd xz procps-ng kmod util-linux \
  qemu-system-x86 qemu-ui-gtk qemu-img edk2-ovmf e2fsprogs rpm-build \
  python3-kickstart desktop-file-utils zip unzip distribution-gpg-keys
make live
bash vm/Live.sh
```

A Cargo-fordítás offline működik. Másik telepített kernel a `KVER` környezeti változóval adható meg. A Live munkamenet a vendégben 1000-es felhasználóként indul. Az alapértelmezett QEMU-indító külön címkézett virtuális adatlemezt ad hozzá. Az indító nem igényel rendszergazdai jogot.

| Parancs | Eredmény |
| --- | --- |
| `make test` | Rust-tesztek, SDL tesztmegjelenítő, sémák, értesítési teszt |
| `make smoke` | QEMU BIOS és OVMF, egérmozgatás, kattintás és újracsatlakoztatás |
| `make verify` | Fejlesztői RPM, a Fedora Kickstart ellenőrzése, Setup-lemez és tartalomellenőrzés |
| `make pack` | `out/WeenOS-0.1.1-VM.zip` a két lemezzel, útmutatóval, SHA-256 listával és indítókkal |
| `cargo run --features desktop` | A natív Store ablak megnyitása fejlesztéshez |

A fejlesztői RPM nincs aláírva. A telepítőlemezhez a build kibontja, majd a telepítőprofil a becsomagolt állományok ellenőrzőösszegét vizsgálja. A telepítőben a céllemezt az ember választja ki. A `Desktop.sh` új, üres qcow2-t használ. Az automatikus letöltő Fedora 45-ös kulcscsomagot igényel. A saját ISO-t megadó felhasználónak a Fedora eredetét és ellenőrzőösszegét már előzetesen ellenőriznie kell.

## Játékok, illesztőprogramok, frissítések

A Desktop Store a felhasználó jóváhagyása után a Flathubról telepít. A Steam, Heroic, Lutris, Prism Launcher, OBS Studio, Discord és Bottles közvetlenül elérhető. A játékprofil az érintett kliensekhez a GameMode indítót használja. A játékok tényleges támogatása címenként, hardverenként és az anti-cheat követelményei szerint eltér. A projekt nem tartalmaz kereskedelmi játékfájlokat.

A Desktop profil az AMD, Intel és NVIDIA firmware-t, a Fedora kernel nyílt meghajtóit, valamint 32 és 64 bites Mesa és Vulkan csomagokat kér. NVIDIA esetén a Rendszer lap a GNOME Software megfelelő keresését nyitja. A gyártói zárt driver külön telepítést igényelhet. A profil nem kapcsolja ki a Secure Bootot, és nem ír át a felhasználó gépén indítási kulcsokat.

A [Fortnite Linux béta](https://www.epicgames.com/help/c-34254770/c-33726977/can-i-play-fortnite-on-linux-a22610900) a hivatalos Epic Games Launcherrel és Protonnal használható, ha a gép megfelel az [Epic követelményeinek](https://onlineservices.epicgames.com/news/introducing-easy-anti-cheat-linux-v2). A Store helyi állapotjelzései részlegesek. A TPM, a Secure Boot, a kernel és az IOMMU jelzései önmagukban nem igazolják a kompatibilitást. A helyi Fortnite virtuális gépen nem támogatott. A Store a felhős alternatívát is megnyitja.

A GNOME Software kezeli a Fedora csomagfrissítéseit. A Ween Desktop munkamenetében egy systemd felhasználói időzítő belépés után, majd hatóránként lekérdezi a nyilvános GitHub Releases legfrissebb stabil kiadását. A `vMAJOR.MINOR.PATCH` címkéjű új verzióról egyszer értesít. Egy egyszerű commit vagy egy előzetes kiadás nem indít értesítést. Az értesítő nem telepít letöltött kódot. Egyedi Ween-frissítéshez új build és tényleges GitHub Release kell.

## Ellenőrzés és korlátok

A Live ISO tesztje QEMU Standard VGA, VirtIO tablet, USB tablet és PS/2 mód, 2 vCPU és 1 GiB mellett futott. A teszt érinti az ablakokat, egeret, témaváltást, tálcát, parancsfuttatást, játékot, leállítást és mentett profilt. A teljes Desktop hálózati telepítése, fizikai GPU-k, valódi játékfiókok és a kiadások éles terítése még nincsenek végigtesztelve. A Live rendszer virtuális gépes tesztelésre való. Ezt az alfát ne használd az elsődleges rendszered helyett.
