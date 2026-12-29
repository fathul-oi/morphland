# Morph
Teman "dynamic island" di desktop Windows (Electron).

## Unggah ke GitHub
Unggah semua isi folder ini, termasuk `.github`. Repo harus **Public**. Actions otomatis membuat rilis berisi `Morph-Setup.exe` di halaman **Releases**.

## Merilis versi baru
1. Naikkan `version` di `package.json` (mis. 0.2.0 → 0.3.0).
2. Ganti isi `CATATAN.md` dengan daftar hal yang baru.
3. Unggah/commit. Pengguna akan ditawari pembaruan (dicek saat Morph dibuka dan tiap 6 jam).

## Jalankan lokal
`npm install` lalu `npm start` (autostart hanya aktif pada versi terpasang). Log: `%APPDATA%\Morph\morph.log`.

## Status 1.0.0
Berbahasa Indonesia. Mode macOS mengubah jendela Morph dan menambah menu bar + Dock; judul jendela aplikasi lain tidak diubah demi keamanan. Lirik online bersifat opsional (judul dan artis dikirim ke lrclib.net). Fitur khusus Windows (media, Dock, volume, kecerahan) belum diuji di Windows. Maskot berupa vektor beranimasi, bukan render 3D seperti referensi.
