# Morph 🫧

**Dynamic island desktop untuk Windows dengan maskot interaktif** — blob hitam
bermata teal, cat meleleh teal-krem-merah, badge oranye huruf M. Morph tinggal
di tepi atas layar: jam, musik + lirik karaoke, volume, kecerahan, baterai,
pengingat minum/gerak/shalat, kirim file dari HP lewat QR, dan mode desktop
macOS. Dibuat dengan **Rust + Slint (GUI murni, tanpa WebView/Electron)**
supaya ringan (±31–36 MB RAM terukur di Linux; cek Task Manager di Windows).

> Repo GitHub proyek ini bernama **morphland**
> (`github.com/fathul-oi/morphland`); nama aplikasinya tetap **Morph**.

![Menu Home Morph](screenshots/morph-home.png)

*English summary: Morph is a lightweight Windows dynamic-island companion
(Rust + Slint, no Electron) with a genuinely animated vector mascot whose eyes
follow your cursor, three display models (Notch / Dynamic / Bubble) with
auto-hide peek, karaoke lyrics for local audio + `.lrc`, drink/move/prayer
reminders (Kemenag angles), QR phone-to-laptop file drop, an optional macOS
menu-bar + magnifying Dock layer, per-user autostart, and in-app updates from
GitHub Releases. MIT licensed. See "Batasan jujur" below for honest limits.*

## Cara memasang (Windows)

1. Unduh **`Morph-Setup.exe`** dari
   [GitHub Releases](https://github.com/fathul-oi/morphland/releases),
   klik dua kali, ikuti wizard bahasa Indonesia. Tidak perlu admin —
   terpasang di `%LOCALAPPDATA%\Programs\Morph`, shortcut di Desktop +
   Start Menu, dan Morph **mulai otomatis saat login** (bisa dimatikan di
   Pengaturan → Umum).
2. Kalau SmartScreen memperingatkan (exe belum ditandatangani kode),
   klik *More info → Run anyway*.
3. Kapsul Morph muncul menempel di tepi atas layar. Klik ▾ untuk panel Home,
   ⚙ untuk Pengaturan (jendela terpisah). Hapus lewat
   *Settings → Apps → Morph* (pengaturan & file unduhan di
   `%APPDATA%\Morph` sengaja tidak ikut terhapus).

## Fitur

### Tiga model tampilan (Pengaturan → Tampilan, atau cepat dari menu Home)
- **Notch** — kapsul menempel rata di tepi atas layar.
- **Dynamic** — kapsul melayang dekat atas, tidak menempel, bisa digeser.
- **Gelembung** — hanya maskot dalam gelembung kaca melayang; sentuh maskotnya
  → terbuka jadi kapsul menempel; idle/klik luar → gelembung lagi.
- Notch/Dynamic **auto-hide**: setelah tidak disentuh (jeda diatur di
  Tampilan) menyusut jadi *peek* kecil yang masih kelihatan; hover/klik peek
  memunculkannya lagi. Di Windows area klik jendela dibatasi mengikuti bentuk
  island, jadi klik di luar bentuknya tembus ke jendela di bawah.

![Notch](screenshots/morph-notch.png)
![Gelembung](screenshots/morph-bubble.png)
![Peek](screenshots/morph-peek.png)

### Maskot beranimasi sungguhan
Rig vektor (bukan gambar diam bergantian): squash/stretch, napas, kedip,
menguap, tidur saat lama idle, tangan melambai/bersedekap/merenggang, dan
prop yang **diambil dari belakang badan** (headset, gelas air, sajadah)
dengan easing. Klik = senang; disentuh berulang = **marah** (ambang diatur di
Pengaturan → Maskot). **Mata mengikuti kursor** hanya dalam jangkauan yang
bisa diatur di sekitar island, lalu kembali ke tengah. Gaya: 3D Clay / Flat
Vector / Pixel / Neon Glass, ukuran island, suara maskot, warna aksen.

### Musik + lirik karaoke
Putar file audio lokal (MP3/FLAC/WAV/OGG/M4A/AAC) atau lagu demo dari
Pengaturan → Musik. Maskot memakai headset, lirik berjalan di kapsul dan kata
yang sedang dinyanyikan disorot teal. Taruh file `.lrc` bernama sama di
samping file audio untuk lirik sinkron asli. Opsi **"Selalu tampil saat musik
diputar"** ada di menu Home dan Pengaturan → Musik: OFF = island sembunyi
(peek + pop-up sebentar saat ganti lagu), ON = tetap tampil ber-lirik.

![Lirik karaoke](screenshots/morph-music.png)

### Pengingat (✓ Sudah / ⏰ Tunda, ada tombol Uji Sekarang)
- **Minum** (default 45 mnt): maskot menyodorkan gelas air sampai kamu klik ✓.
- **Gerak/peregangan** (default 60 mnt): maskot merenggangkan badan, ikuti dia.
- **Shalat/adzan**: jadwal dihitung astronomi dengan sudut Kemenag RI
  (Subuh 20°, Isya 18°, +2 menit ihtiyath), 22 kota Indonesia pilihan,
  shalat berikutnya + hitung mundur tampil di island & Pengaturan. Saat
  waktunya tiba maskot mendengar, membentangkan sajadah, dan menunggu.
- Interval dan lama tunda bisa diatur.

![Pengingat minum](screenshots/morph-drink.png)

### Kirim File dari HP (QR)
Pengaturan → Kirim File menampilkan QR. HP dan laptop harus satu Wi-Fi;
pindai QR, pilih file, file masuk folder unduhan Morph
(`%APPDATA%\Morph\Unduhan`). Keamanan: token acak kriptografis 128-bit di
URL, batas 100 MB, nama file disanitasi (path traversal dibuang), file tidak
pernah dijalankan otomatis, server bisa dimatikan dari saklar. Kalau Windows
Firewall bertanya, izinkan **jaringan privat** saja.

![Kirim File QR](screenshots/morph-settings-qr.png)

### Mode macOS (dua saklar terpisah di Pengaturan → Tampilan)
- **Desktop macOS**: menu bar translusen di atas (menu Morph/File/Musik/
  Pengingat/Tampilan berfungsi, baterai + jam asli) dan Dock di bawah yang
  **membesar saat hover**, indikator titik app yang dibuka dari Dock,
  auto-hide opsional, kapsul Morph terintegrasi di tengah atas. Ikon Dock
  membuka aplikasi Windows sungguhan sebisa mungkin (File Explorer, Edge,
  Paint, Recycle Bin, dll).
- **Jendela macOS**: tombol traffic-light merah/kuning/hijau di kiri atas
  jendela Morph (tutup/sembunyikan/besarkan berfungsi). Jendela aplikasi lain
  **sengaja tidak diubah** — merestyle title bar semua app Windows tidak aman.

![Desktop macOS + Dock](screenshots/morph-mac.png)

### Pengaturan (jendela sendiri, Bahasa Indonesia)
Umum (autostart, mulai diminimalkan, selalu di atas, **Cek Pembaruan**),
Musik, Pengingat, Maskot, Kirim File, Tampilan. Tersimpan di
`%APPDATA%\Morph\morph.conf` dan dimuat lagi saat mulai.

![Pengaturan](screenshots/morph-settings.png)

### Pembaruan otomatis (GitHub Releases)
Morph mengecek rilis terbaru di
`github.com/fathul-oi/morphland` saat mulai dan lewat tombol
**Cek Pembaruan** (Pengaturan → Umum). Kalau ada versi baru, notifikasi
menampilkan versi + catatan rilis; tombol **Unduh** mengunduh
`Morph-Setup.exe` di dalam aplikasi dengan progres, memverifikasi ukuran
(dan SHA-256 bila digest tersedia dari GitHub), lalu menawarkan **Pasang
Sekarang** — installer tidak pernah dijalankan tanpa klik persetujuanmu.
Hanya HTTPS ke `api.github.com`/`github.com` yang diizinkan. Slug repo ada di
konstanta `UPDATE_REPO` (`src/main.rs`) dan bisa diganti lewat
`update_repo=` di `morph.conf`.

### Lainnya
- **Autostart** per-user tanpa admin (registry HKCU Run), default ON; saklar
  Pengaturan → Umum benar-benar menambah/menghapus registrasi.
- Baterai dibaca asli dari Windows; kecerahan diterapkan lewat WMI Windows
  (di laptop tanpa dukungan WMI, penggeser hanya tersimpan); volume adalah
  volume Morph sendiri.
- Idle CPU ~0 (animasi di-throttle saat peek/sembunyi), `morph.log` ditulis
  saat mulai/error (folder temp + folder aplikasi).

## Build sendiri

Syarat: Rust stabil + (Windows) Visual Studio Build Tools workload C++.

```powershell
cargo build --release
.\target\release\morph.exe
```

Atau klik dua kali `build.bat` (memasang Rust bila belum ada, compile, jalankan).

**Installer NSIS** (butuh [NSIS](https://nsis.sourceforge.io)):

```powershell
cargo build --release --target x86_64-pc-windows-msvc
makensis installer.nsi   # menghasilkan Morph-Setup.exe
```

Cross-compile dari Linux (jalur paket resmi):
`cargo xwin build --release --target x86_64-pc-windows-msvc` lalu
`makensis installer.nsi`.

**GitHub Actions**: `.github/workflows/windows.yml` membangun di
`windows-latest` (Rust MSVC + NSIS), mengunggah artifact `Morph-Setup.exe`,
dan saat tag `v*` diterbitkan membuat GitHub Release berisi installer +
catatan rilis. Rilis itulah yang dibaca cek pembaruan di aplikasi.

## Menguji cek pembaruan tanpa rilis asli

Mode uji terdokumentasi (hanya untuk pengujian lokal; default tetap GitHub):

```bash
# terminal 1: mock GitHub Releases lokal (contoh di tests/mock_update.py)
python3 tests/mock_update.py 18901
# terminal 2: cek + unduh + verifikasi ukuran/SHA-256, tanpa GUI
MORPH_UPDATE_URL=http://127.0.0.1:18901/repos/fathul-oi/morphland/releases/latest \
MORPH_CHECK_UPDATE_CLI=1 ./target/release/morph
```

`MORPH_UPDATE_URL` hanya menerima host GitHub HTTPS atau `127.0.0.1`/
`localhost` untuk uji; URL lain ditolak.

## Batasan jujur

- **Belum diuji di laptop Windows & HP sungguhan** oleh pembuat paket ini:
  exe dibangun MSVC (jalur yang terbukti jalan untuk Lyrion di laptop yang
  sama), QR diuji dengan curl, UI diverifikasi screenshot di Linux. Kalau
  jendela tidak muncul di Windows, kirim isi `morph.log`.
- Deteksi lagu dari aplikasi lain (Spotify/browser) belum ada; headset +
  lirik bekerja untuk musik yang diputar dari dalam Morph / demo.
- Volume = volume Morph, bukan volume sistem Windows. Kecerahan lewat WMI
  (tidak semua monitor mendukung). Baterai & jam asli.
- Traffic-light macOS hanya jendela Morph; Dock membuka app Windows
  padanannya, indikator "berjalan" hanya untuk app yang dibuka dari Dock
  sesi ini.
- Jadwal shalat hasil hitungan astronomi, bisa beda ±1–2 menit dari jadwal
  resmi setempat; kota pilihan tetap (belum bisa ketik koordinat sendiri).
- Gaya maskot Pixel/Flat/Neon adalah variasi rig vektor yang sama, belum
  gambar penuh seperti lembar desain di `assets/design/`.
- Belum ada ikon system tray; keluar lewat Pengaturan → Umum.

## Lisensi & kredit

[MIT](LICENSE) © 2026 Fathul. Aset desain (lembar karakter, pose, storyboard,
ikon) ada di `assets/design/` dan `assets/icon.*`, dibuat untuk proyek Morph
milik Fathul. Dibangun dengan Rust, Slint, rodio, qrcode, ureq/rustls.
