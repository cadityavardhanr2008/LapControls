; The installer for Windows: for this person only, so it needs no administrator. tools/build-windows.sh gives VERSION, FROM, ICON and OUT.
Unicode true
!include "MUI2.nsh"
!include "FileFunc.nsh"
Name "LapControls"
OutFile "${OUT}"
InstallDir "$LOCALAPPDATA\Programs\LapControls"
RequestExecutionLevel user
SetCompressor /SOLID lzma
!define MUI_ICON "${ICON}"
!define MUI_UNICON "${ICON}"
!define KEY "Software\Microsoft\Windows\CurrentVersion\Uninstall\LapControls"
!define MUI_FINISHPAGE_RUN "$INSTDIR\LapControls.exe"
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_PAGE_FINISH
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE "English"

; a program that runs can't be replaced
!macro Stop
  nsExec::Exec 'taskkill /IM LapControls.exe /F'
  Pop $0
  Sleep 500
!macroend

Section
  !insertmacro Stop
  SetOutPath "$INSTDIR"
  RMDir /r "$INSTDIR\resources"
  File /r "${FROM}/*"
  CreateShortcut "$SMPROGRAMS\LapControls.lnk" "$INSTDIR\LapControls.exe"
  WriteUninstaller "$INSTDIR\uninstall.exe"
  WriteRegStr HKCU "${KEY}" "DisplayName" "LapControls"
  WriteRegStr HKCU "${KEY}" "DisplayVersion" "${VERSION}"
  WriteRegStr HKCU "${KEY}" "Publisher" "C Aditya Vardhan Reddy"
  WriteRegStr HKCU "${KEY}" "DisplayIcon" "$INSTDIR\LapControls.exe"
  WriteRegStr HKCU "${KEY}" "UninstallString" '"$INSTDIR\uninstall.exe"'
  WriteRegDWORD HKCU "${KEY}" "NoModify" 1
  WriteRegDWORD HKCU "${KEY}" "NoRepair" 1
  ${GetSize} "$INSTDIR" "/S=0K" $0 $1 $2
  WriteRegDWORD HKCU "${KEY}" "EstimatedSize" $0
  ; the settings window is drawn by Edge's WebView2, which Windows 11 brings along and some older Windows 10 don't
  ReadRegStr $0 HKLM "SOFTWARE\WOW6432Node\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}" "pv"
  StrCmp $0 "" 0 done
  ReadRegStr $0 HKLM "SOFTWARE\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}" "pv"
  StrCmp $0 "" 0 done
  ReadRegStr $0 HKCU "Software\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}" "pv"
  StrCmp $0 "" 0 done
  MessageBox MB_YESNO "LapControls needs Microsoft's free WebView2 for its settings window, and this computer doesn't have it yet. Open Microsoft's page to get it?" /SD IDNO IDNO done
  ExecShell "open" "https://developer.microsoft.com/microsoft-edge/webview2/consumer/"
  done:
SectionEnd

Section "Uninstall"
  !insertmacro Stop
  Delete "$SMPROGRAMS\LapControls.lnk"
  RMDir /r "$INSTDIR\resources"
  Delete "$INSTDIR\LapControls.exe"
  Delete "$INSTDIR\*.dll"
  Delete "$INSTDIR\uninstall.exe"
  RMDir "$INSTDIR"
  DeleteRegKey HKCU "${KEY}"
  DeleteRegValue HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "LapControls" ; what makes it open at login
SectionEnd
