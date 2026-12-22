; Umbra Reimagined: per-user NSIS installer (no admin, no WebView2: the app is one native exe).
; Built by scripts/build-release.ps1, which passes /DVERSION=<x.y.z> /DEXE=<umbra-reimagined.exe> /DOUTFILE=<setup.exe>.
;
; Switches:  /S         silent (the in-app updater runs « /S /RELAUNCH »)
;            /RELAUNCH  start Umbra Reimagined once installed
;            /WIPEDATA  (uninstaller only) also delete %APPDATA%\umbra-reimagined
;
; Upgrade and uninstall close a running copy with « umbra-reimagined.exe --quit »: WM_CLOSE to its sentinel, which
; restores the Windows taskbar first, then waits for it, its guardian and its Win key helper to end.
;
; An installed Lucent Obsidian is closed, never uninstalled: only one of the two docks can run at a time. The first start
; copies its settings from %APPDATA%\lucent-obsidian, which stays as it was.

!ifndef VERSION
  !error "pass /DVERSION=x.y.z"
!endif
!ifndef EXE
  !error "pass /DEXE=<path to umbra-reimagined.exe>"
!endif
!ifndef OUTFILE
  !define OUTFILE "UmbraReimagined_${VERSION}_x64-setup.exe"
!endif

!define NAME "Umbra Reimagined"
!define BIN "umbra-reimagined.exe"
!define UNINSTKEY "Software\Microsoft\Windows\CurrentVersion\Uninstall\UmbraReimagined"
!define ICON "${__FILEDIR__}\..\..\crates\lucent-app\resources\umbra-reimagined.ico"

Unicode true
ManifestDPIAware true
ManifestSupportedOS all
RequestExecutionLevel user
SetCompressor /SOLID lzma
Name "${NAME}"
OutFile "${OUTFILE}"
InstallDir "$LOCALAPPDATA\${NAME}"
InstallDirRegKey HKCU "${UNINSTKEY}" "InstallLocation"
BrandingText "${NAME} ${VERSION}"

VIProductVersion "${VERSION}.0"
VIAddVersionKey "ProductName" "${NAME}"
VIAddVersionKey "FileDescription" "${NAME} installer"
VIAddVersionKey "CompanyName" "bee_1212"
VIAddVersionKey "LegalCopyright" "MIT. Based on Lucent Obsidian by Ayoub-Yone."
VIAddVersionKey "FileVersion" "${VERSION}"
VIAddVersionKey "ProductVersion" "${VERSION}"

!include "MUI2.nsh"
!include "LogicLib.nsh"
!include "FileFunc.nsh"
!include "x64.nsh"
!include "WinVer.nsh"

!define MUI_ICON "${ICON}"
!define MUI_UNICON "${ICON}"
!define MUI_ABORTWARNING
!define MUI_FINISHPAGE_RUN "$INSTDIR\${BIN}"

Var Relaunch

!insertmacro MUI_PAGE_DIRECTORY
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_PAGE_FINISH
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES

!insertmacro MUI_LANGUAGE "English"
!insertmacro MUI_LANGUAGE "French"
!insertmacro MUI_LANGUAGE "Spanish"
!insertmacro MUI_LANGUAGE "German"
!insertmacro MUI_LANGUAGE "Turkish"
!insertmacro MUI_LANGUAGE "Arabic"
!insertmacro MUI_LANGUAGE "Japanese"
!insertmacro MUI_LANGUAGE "PortugueseBR"
!insertmacro MUI_LANGUAGE "Italian"
!insertmacro MUI_LANGUAGE "Russian"
!insertmacro MUI_LANGUAGE "Korean"
!insertmacro MUI_LANGUAGE "SimpChinese"
!insertmacro MUI_LANGUAGE "Dutch"
!insertmacro MUI_LANGUAGE "Farsi"
!insertmacro MUI_LANGUAGE "Polish"
!insertmacro MUI_LANGUAGE "Hebrew"

Function .onInit
  ${IfNot} ${RunningX64}
  ${OrIfNot} ${AtLeastWin10}
    MessageBox MB_ICONSTOP "${NAME} needs 64-bit Windows 10 or later." /SD IDOK
    Abort
  ${EndIf}
  ; The pages follow Windows' display language (one of the 16 above, else English): no language prompt.
  SetRegView 64
  StrCpy $Relaunch 0
  ${GetParameters} $0
  ClearErrors
  ${GetOptions} $0 "/RELAUNCH" $1
  ${IfNot} ${Errors}
    StrCpy $Relaunch 1
  ${EndIf}
FunctionEnd

; Close whatever copy runs from any folder, Lucent included. The new exe does it (extracted under its own name, which is what --quit
; matches), so this also works when the installed one is missing or broken.
Function CloseRunning
  InitPluginsDir
  SetOutPath "$PLUGINSDIR"
  File "/oname=${BIN}" "${EXE}"
  nsExec::Exec '"$PLUGINSDIR\${BIN}" --quit'
  Pop $0
  Delete "$PLUGINSDIR\${BIN}"
FunctionEnd

Section "Install"
  Call CloseRunning
  SetOutPath "$INSTDIR"
  ; The exe can stay locked a moment after its process ended (antivirus scan): retry for 5 s before asking.
  StrCpy $1 0
  retry:
    ClearErrors
    SetOverwrite try
    File "${EXE}"
    ${If} ${Errors}
    ${AndIf} $1 < 10
      IntOp $1 $1 + 1
      Sleep 500
      Goto retry
    ${EndIf}
  SetOverwrite on
  ${If} ${Errors}
    MessageBox MB_RETRYCANCEL|MB_ICONEXCLAMATION "$INSTDIR\${BIN} is in use. Close ${NAME} and retry." /SD IDCANCEL IDRETRY retry
    Abort
  ${EndIf}

  WriteUninstaller "$INSTDIR\uninstall.exe"
  ; Umbra replaces the taskbar by default: the shortcut starts it with --hide-taskbar (taken only once the dock is
  ; up, given back on every exit; Settings > Taskbar « Keep » leaves Windows' taskbar alone).
  CreateShortcut "$SMPROGRAMS\${NAME}.lnk" "$INSTDIR\${BIN}" "--hide-taskbar"

  WriteRegStr HKCU "${UNINSTKEY}" "DisplayName" "${NAME}"
  WriteRegStr HKCU "${UNINSTKEY}" "DisplayVersion" "${VERSION}"
  WriteRegStr HKCU "${UNINSTKEY}" "Publisher" "bee_1212"
  WriteRegStr HKCU "${UNINSTKEY}" "DisplayIcon" "$\"$INSTDIR\${BIN}$\""
  WriteRegStr HKCU "${UNINSTKEY}" "InstallLocation" "$INSTDIR"
  WriteRegStr HKCU "${UNINSTKEY}" "UninstallString" "$\"$INSTDIR\uninstall.exe$\""
  WriteRegStr HKCU "${UNINSTKEY}" "QuietUninstallString" "$\"$INSTDIR\uninstall.exe$\" /S"
  WriteRegDWORD HKCU "${UNINSTKEY}" "NoModify" 1
  WriteRegDWORD HKCU "${UNINSTKEY}" "NoRepair" 1
  ${GetSize} "$INSTDIR" "/S=0K" $0 $1 $2
  WriteRegDWORD HKCU "${UNINSTKEY}" "EstimatedSize" $0

  ${If} $Relaunch = 1
    Exec '"$INSTDIR\${BIN}" --hide-taskbar'
  ${EndIf}
SectionEnd

Function un.onInit
  SetRegView 64
FunctionEnd

Section "Uninstall"
  ${If} ${FileExists} "$INSTDIR\${BIN}"
    nsExec::Exec '"$INSTDIR\${BIN}" --quit'
    Pop $0
  ${EndIf}
  ; The administrator key helper (Settings > General), if it was turned on: Windows asks for admin rights. Never asked in a
  ; silent run.
  ${IfNot} ${Silent}
  ${AndIf} ${FileExists} "$PROGRAMFILES64\Umbra Reimagined Keys\*.*"
    ExecShellWait "runas" "$INSTDIR\${BIN}" "--lucent-admin-keys off"
  ${EndIf}
  Delete "$INSTDIR\${BIN}"
  Delete "$INSTDIR\uninstall.exe"
  RMDir "$INSTDIR"
  Delete "$SMPROGRAMS\${NAME}.lnk"
  Delete "$DESKTOP\${NAME}.lnk"
  DeleteRegValue HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "UmbraReimagined"
  DeleteRegKey HKCU "${UNINSTKEY}"
  ; The name Windows shows on the app's notifications (notify.rs).
  DeleteRegKey HKCU "Software\Classes\AppUserModelId\com.xldbee1212.umbra-reimagined"
  ; The graphics card asked for this exe (dxgi_capture.rs).
  DeleteRegValue HKCU "Software\Microsoft\DirectX\UserGpuPreferences" "$INSTDIR\${BIN}"

  ; Settings, widgets and the taskbar state stay unless asked: an uninstall is not a reset. The taskbar state and log are
  ; in « lucent », which Lucent uses too: never touched.
  ${GetParameters} $0
  ClearErrors
  ${GetOptions} $0 "/WIPEDATA" $1
  ${IfNot} ${Errors}
    RMDir /r "$APPDATA\umbra-reimagined"
  ${EndIf}
SectionEnd
