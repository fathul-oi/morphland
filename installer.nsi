Unicode true
!include MUI2.nsh
Name "Morph"
OutFile "Morph-Setup.exe"
InstallDir "$LOCALAPPDATA\Programs\Morph"
RequestExecutionLevel user
!define MUI_ICON "src\morph-icon.ico"
!define UN "Software\Microsoft\Windows\CurrentVersion\Uninstall\Morph"
!define MUI_FINISHPAGE_RUN "$INSTDIR\Morph.exe"
!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_PAGE_FINISH
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE "Indonesian"
Section
  nsExec::Exec 'taskkill /F /IM Morph.exe'
  SetOutPath "$INSTDIR"
  File /r "dist\Morph-win32-x64\*"
  File "src\morph-icon.ico"
  CreateShortcut "$DESKTOP\Morph.lnk" "$INSTDIR\Morph.exe" "" "$INSTDIR\morph-icon.ico"
  CreateShortcut "$SMPROGRAMS\Morph.lnk" "$INSTDIR\Morph.exe" "" "$INSTDIR\morph-icon.ico"
  WriteUninstaller "$INSTDIR\Uninstall.exe"
  WriteRegStr HKCU "${UN}" "DisplayName" "Morph"
  WriteRegStr HKCU "${UN}" "DisplayIcon" "$INSTDIR\morph-icon.ico"
  WriteRegStr HKCU "${UN}" "UninstallString" '"$INSTDIR\Uninstall.exe"'
SectionEnd
Section Uninstall
  nsExec::Exec 'taskkill /F /IM Morph.exe'
  DeleteRegValue HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "Morph"
  DeleteRegKey HKCU "${UN}"
  Delete "$DESKTOP\Morph.lnk"
  Delete "$SMPROGRAMS\Morph.lnk"
  RMDir /r "$INSTDIR"
SectionEnd
