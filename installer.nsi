; Installer Morph — meniru pola installer Lyrion buatan Claude:
; per-user (tanpa admin), bahasa Indonesian, shortcut Desktop + Start Menu,
; uninstaller + entri registry, halaman finish langsung menjalankan Morph.
;
; Cara build (dari folder morph/):
;   cargo xwin build --release --target x86_64-pc-windows-msvc
;   makensis installer.nsi
; Exe yang dikemas default hasil build MSVC di
; target\x86_64-pc-windows-msvc\release\morph.exe
; (jalur yang terbukti jalan di laptop Qin Mu; jangan ganti ke mingw).
; Untuk mengemas exe lain: makensis -DMORPH_EXE=path\ke\Morph.exe installer.nsi

Unicode true
!include "MUI2.nsh"
Name "Morph"
OutFile "Morph-Setup.exe"
RequestExecutionLevel user
InstallDir "$LOCALAPPDATA\Programs\Morph"
SetCompressor /SOLID lzma
!define UNKEY "Software\Microsoft\Windows\CurrentVersion\Uninstall\Morph"
!define MUI_ICON "assets\icon.ico"
!define MUI_UNICON "assets\icon.ico"
!define MUI_FINISHPAGE_RUN "$INSTDIR\Morph.exe"
!define MUI_WELCOMEPAGE_TITLE "Selamat datang di Morph"
!define MUI_WELCOMEPAGE_TEXT "Morph adalah dynamic island desktop dengan maskot interaktif.$\r$\n$\r$\nInstaller ini memasang Morph untuk pengguna ini saja (tanpa admin) dan mendaftarkannya agar mulai otomatis saat login. Klik Berikutnya untuk melanjutkan."
!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_LICENSE "LICENSE"
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_PAGE_FINISH
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE "Indonesian"

!ifndef MORPH_EXE
  !define MORPH_EXE "target\x86_64-pc-windows-msvc\release\morph.exe"
!endif

Section
  SetOutPath "$INSTDIR"
  File /oname=Morph.exe "${MORPH_EXE}"
  File "README.md"
  File "LICENSE"
  WriteUninstaller "$INSTDIR\Uninstall.exe"
  CreateShortcut "$DESKTOP\Morph.lnk" "$INSTDIR\Morph.exe" "" "$INSTDIR\Morph.exe" 0
  CreateShortcut "$SMPROGRAMS\Morph.lnk" "$INSTDIR\Morph.exe" "" "$INSTDIR\Morph.exe" 0
  WriteRegStr HKCU "${UNKEY}" "DisplayName" "Morph"
  WriteRegStr HKCU "${UNKEY}" "DisplayIcon" "$INSTDIR\Morph.exe"
  WriteRegStr HKCU "${UNKEY}" "DisplayVersion" "0.1.0"
  WriteRegStr HKCU "${UNKEY}" "Publisher" "Qin Mu"
  WriteRegStr HKCU "${UNKEY}" "UninstallString" '"$INSTDIR\Uninstall.exe"'
  ; Autostart default ON (per-user, tanpa admin); saklar di Pengaturan -> Umum
  ; menambah/menghapus nilai yang sama.
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "Morph" '"$INSTDIR\Morph.exe"' 
SectionEnd

Section "Uninstall"
  Delete "$DESKTOP\Morph.lnk"
  Delete "$SMPROGRAMS\Morph.lnk"
  Delete "$INSTDIR\Morph.exe"
  Delete "$INSTDIR\README.md"
  Delete "$INSTDIR\LICENSE"
  Delete "$INSTDIR\Uninstall.exe"
  RMDir "$INSTDIR"
  ; Pengaturan & file unduhan di %APPDATA%\Morph sengaja TIDAK dihapus,
  ; supaya file kiriman dari HP tidak ikut hilang saat uninstall.
  DeleteRegValue HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "Morph"
  DeleteRegKey HKCU "${UNKEY}"
SectionEnd
