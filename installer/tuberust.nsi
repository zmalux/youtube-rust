Unicode true
!include MUI2.nsh
Name "TubeRust"
OutFile "${OUT}"
InstallDir "$LOCALAPPDATA\Programs\TubeRust"
RequestExecutionLevel user
SetCompressor /SOLID lzma
!define UNINST "Software\Microsoft\Windows\CurrentVersion\Uninstall\TubeRust"
!define WV2 "Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}"
!define MUI_ICON "..\assets\icon.ico"
!define MUI_UNICON "..\assets\icon.ico"
!define MUI_FINISHPAGE_RUN "$INSTDIR\tuberust.exe"
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_PAGE_FINISH
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE "PortugueseBR"

Section
  IfFileExists "$INSTDIR\tuberust.exe" 0 +3
    ExecWait '"$INSTDIR\tuberust.exe" --quit'
    Sleep 1500
  SetOutPath "$INSTDIR"
  File "${BIN}\tuberust.exe"
  File "${BIN}\WebView2Loader.dll"
  WriteUninstaller "$INSTDIR\desinstalar.exe"
  CreateShortcut "$SMPROGRAMS\TubeRust.lnk" "$INSTDIR\tuberust.exe"
  CreateShortcut "$DESKTOP\TubeRust.lnk" "$INSTDIR\tuberust.exe"
  WriteRegStr HKCU "${UNINST}" "DisplayName" "TubeRust"
  WriteRegStr HKCU "${UNINST}" "DisplayVersion" "${VERSION}"
  WriteRegStr HKCU "${UNINST}" "DisplayIcon" "$INSTDIR\tuberust.exe"
  WriteRegStr HKCU "${UNINST}" "UninstallString" '"$INSTDIR\desinstalar.exe"'
  WriteRegDWORD HKCU "${UNINST}" "NoModify" 1
  WriteRegDWORD HKCU "${UNINST}" "NoRepair" 1

  ; O WebView2 já vem no Windows 11 e na maioria dos Windows 10.
  ReadRegStr $0 HKLM "SOFTWARE\WOW6432Node\${WV2}" "pv"
  StrCmp $0 "" 0 done
  ReadRegStr $0 HKCU "Software\${WV2}" "pv"
  StrCmp $0 "" 0 done
  MessageBox MB_YESNO|MB_ICONINFORMATION "O TubeRust precisa do Microsoft WebView2, que não foi encontrado. Abrir a página de download?" IDNO done
  ExecShell "open" "https://developer.microsoft.com/microsoft-edge/webview2/"
  done:
SectionEnd

Section "Uninstall"
  ExecWait '"$INSTDIR\tuberust.exe" --quit'
  Sleep 1500
  Delete "$INSTDIR\tuberust.exe"
  Delete "$INSTDIR\WebView2Loader.dll"
  Delete "$INSTDIR\desinstalar.exe"
  RMDir "$INSTDIR"
  Delete "$SMPROGRAMS\TubeRust.lnk"
  Delete "$DESKTOP\TubeRust.lnk"
  DeleteRegKey HKCU "${UNINST}"
  MessageBox MB_YESNO|MB_ICONQUESTION|MB_DEFBUTTON2 "Apagar também o login e as preferências salvas?" IDNO keep
  RMDir /r "$LOCALAPPDATA\TubeRust"
  keep:
SectionEnd
