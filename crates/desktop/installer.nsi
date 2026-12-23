; RBX Tools' per-user installer, built by scripts/package-desktop.ps1, which
; defines VERSION, EXECUTABLE (the file to install) and OUTPUT.
;
; It upgrades copies installed by the earlier Tauri installer in place, so the
; folder, file names, registry keys and shortcuts below must stay as they are.

Unicode true
ManifestDPIAware true
ManifestDPIAwareness PerMonitorV2
SetCompressor /SOLID lzma

!include MUI2.nsh
!include FileFunc.nsh
!include LogicLib.nsh
!include "Win\COM.nsh"
!include "Win\Propkey.nsh"

!define NAME "RBX Tools"
!define BINARY "rbx-tools.exe"
; Names the settings folders and the shortcuts' taskbar group.
!define APP_ID "dev.rbxtools.desktop"
!define INSTALL_KEY "Software\rbxtools\${NAME}"
!define UNINSTALL_KEY "Software\Microsoft\Windows\CurrentVersion\Uninstall\${NAME}"
!define START_MENU_SHORTCUT "$SMPROGRAMS\${NAME}\${NAME}.lnk"
!define DESKTOP_SHORTCUT "$DESKTOP\${NAME}.lnk"

Name "${NAME}"
BrandingText " "
OutFile "${OUTPUT}"
RequestExecutionLevel user
InstallDir "$LOCALAPPDATA\${NAME}"
; An earlier install's folder wins over the default.
InstallDirRegKey HKCU "${INSTALL_KEY}" ""

VIProductVersion "${VERSION}.0"
VIAddVersionKey "ProductName" "${NAME}"
VIAddVersionKey "FileDescription" "${NAME}"
VIAddVersionKey "LegalCopyright" ""
VIAddVersionKey "FileVersion" "${VERSION}"
VIAddVersionKey "ProductVersion" "${VERSION}"

!define MUI_ICON "${__FILEDIR__}\..\..\assets\app-icon.ico"
!define MUI_UNICON "${MUI_ICON}"

!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_DIRECTORY
!insertmacro MUI_PAGE_INSTFILES
!define MUI_FINISHPAGE_NOAUTOCLOSE
!define MUI_FINISHPAGE_RUN "$INSTDIR\${BINARY}"
!define MUI_FINISHPAGE_SHOWREADME
!define MUI_FINISHPAGE_SHOWREADME_TEXT "Create desktop shortcut"
!define MUI_FINISHPAGE_SHOWREADME_FUNCTION CreateDesktopShortcut
!insertmacro MUI_PAGE_FINISH

Var DeleteData
!define MUI_PAGE_CUSTOMFUNCTION_LEAVE un.AskDeleteData
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES

!insertmacro MUI_LANGUAGE "English"

; Asks a running copy to close and waits until its executable is free. It is
; never killed: closing is what brings a paused Steam back online.
!macro CloseRunningApp un
Function ${un}CloseRunningApp
  ${IfNot} ${FileExists} "$INSTDIR\${BINARY}"
    Return
  ${EndIf}
  StrCpy $0 0
  check:
  ClearErrors
  FileOpen $1 "$INSTDIR\${BINARY}" a ; fails while the app runs
  ${IfNot} ${Errors}
    FileClose $1
    Return
  ${EndIf}
  ${If} $0 = 0
    ${If} ${Cmd} `MessageBox MB_OKCANCEL|MB_ICONEXCLAMATION "${NAME} is running. Click OK to close it and continue." /SD IDOK IDCANCEL`
      Abort "${NAME} is still running."
    ${EndIf}
    nsExec::Exec '"$SYSDIR\taskkill.exe" /IM ${BINARY}'
    Pop $1
  ${EndIf}
  Sleep 250
  IntOp $0 $0 + 1
  ${If} $0 = 60
    ${If} ${Silent}
      Abort "${NAME} did not close."
    ${EndIf}
    StrCpy $0 0
  ${EndIf}
  Goto check
FunctionEnd
!macroend
!insertmacro CloseRunningApp ""
!insertmacro CloseRunningApp "un."

; Creates a shortcut that shares the taskbar group of existing pins.
!macro CreateAppShortcut shortcut
  CreateShortcut "${shortcut}" "$INSTDIR\${BINARY}"
  !insertmacro ComHlpr_CreateInProcInstance ${CLSID_ShellLink} ${IID_IShellLink} r0 ""
  ${If} $0 P<> 0
    ${IUnknown::QueryInterface} $0 '("${IID_IPersistFile}",.r1)'
    ${If} $1 P<> 0
      ${IPersistFile::Load} $1 '("${shortcut}", ${STGM_READWRITE})'
      ${IUnknown::QueryInterface} $0 '("${IID_IPropertyStore}",.r2)'
      ${If} $2 P<> 0
        System::Call 'Oleaut32::SysAllocString(w "${APP_ID}") i.r3'
        System::Call '*${SYSSTRUCT_PROPERTYKEY}(${PKEY_AppUserModel_ID})p.r4'
        System::Call '*${SYSSTRUCT_PROPVARIANT}(${VT_BSTR},,&i4 $3)p.r5'
        ${IPropertyStore::SetValue} $2 '($4,$5)'
        System::Call 'Oleaut32::SysFreeString($3)'
        System::Free $4
        System::Free $5
        ${IPropertyStore::Commit} $2 ""
        ${IUnknown::Release} $2 ""
        ${IPersistFile::Save} $1 '("${shortcut}",1)'
      ${EndIf}
      ${IUnknown::Release} $1 ""
    ${EndIf}
    ${IUnknown::Release} $0 ""
  ${EndIf}
!macroend

; Unpins and deletes a shortcut, if it starts this installed copy.
!macro DeleteAppShortcut shortcut
  StrCpy $3 0
  !insertmacro ComHlpr_CreateInProcInstance ${CLSID_ShellLink} ${IID_IShellLink} r0 ""
  ${If} $0 P<> 0
    ${IUnknown::QueryInterface} $0 '("${IID_IPersistFile}",.r1)'
    ${If} $1 P<> 0
      ${IPersistFile::Load} $1 '("${shortcut}", ${STGM_READ})'
      ${IShellLink::GetPath} $0 '(.r2, ${NSIS_MAX_STRLEN}, 0, 0x4)' ; SLGP_RAWPATH
      ${If} $2 == "$INSTDIR\${BINARY}"
        StrCpy $3 1
      ${EndIf}
      ${IUnknown::Release} $1 ""
    ${EndIf}
    ${IUnknown::Release} $0 ""
  ${EndIf}
  ${If} $3 = 1
    !insertmacro ComHlpr_CreateInProcInstance ${CLSID_StartMenuPin} ${IID_IStartMenuPinnedList} r0 ""
    ${If} $0 P<> 0
      System::Call 'SHELL32::SHCreateItemFromParsingName(ws, p0, g "${IID_IShellItem}", *p0r1)' "${shortcut}"
      ${If} $1 P<> 0
        ${IStartMenuPinnedList::RemoveFromList} $0 '(r1)'
        ${IUnknown::Release} $1 ""
      ${EndIf}
      ${IUnknown::Release} $0 ""
    ${EndIf}
    Delete "${shortcut}"
  ${EndIf}
!macroend

Function CreateDesktopShortcut
  !insertmacro CreateAppShortcut "${DESKTOP_SHORTCUT}"
FunctionEnd

Section Install
  SetOutPath $INSTDIR
  Call CloseRunningApp
  File "/oname=${BINARY}" "${EXECUTABLE}"
  WriteUninstaller "$INSTDIR\uninstall.exe"

  WriteRegStr HKCU "${INSTALL_KEY}" "" $INSTDIR
  WriteRegStr HKCU "${UNINSTALL_KEY}" "MainBinaryName" "${BINARY}"
  WriteRegStr HKCU "${UNINSTALL_KEY}" "DisplayName" "${NAME}"
  WriteRegStr HKCU "${UNINSTALL_KEY}" "DisplayIcon" "$\"$INSTDIR\${BINARY}$\""
  WriteRegStr HKCU "${UNINSTALL_KEY}" "DisplayVersion" "${VERSION}"
  WriteRegStr HKCU "${UNINSTALL_KEY}" "Publisher" "rbxtools"
  WriteRegStr HKCU "${UNINSTALL_KEY}" "InstallLocation" "$\"$INSTDIR$\""
  WriteRegStr HKCU "${UNINSTALL_KEY}" "UninstallString" "$\"$INSTDIR\uninstall.exe$\""
  WriteRegDWORD HKCU "${UNINSTALL_KEY}" "NoModify" 1
  WriteRegDWORD HKCU "${UNINSTALL_KEY}" "NoRepair" 1
  ${GetSize} "$INSTDIR" "/S=0K /G=0" $0 $1 $2
  WriteRegDWORD HKCU "${UNINSTALL_KEY}" "EstimatedSize" $0

  CreateDirectory "$SMPROGRAMS\${NAME}"
  !insertmacro CreateAppShortcut "${START_MENU_SHORTCUT}"
  ${If} ${Silent}
    Call CreateDesktopShortcut
  ${EndIf}
SectionEnd

Function un.AskDeleteData
  StrCpy $DeleteData 0
  MessageBox MB_YESNO|MB_DEFBUTTON2|MB_ICONQUESTION "Also delete your ${NAME} settings and LoadShare groups?" IDNO +2
  StrCpy $DeleteData 1
FunctionEnd

Section Uninstall
  Call un.CloseRunningApp
  Delete "$INSTDIR\${BINARY}"
  Delete "$INSTDIR\uninstall.exe"
  RMDir "$INSTDIR"

  !insertmacro DeleteAppShortcut "${START_MENU_SHORTCUT}"
  RMDir "$SMPROGRAMS\${NAME}"
  !insertmacro DeleteAppShortcut "${DESKTOP_SHORTCUT}"
  DeleteRegKey HKCU "${UNINSTALL_KEY}"

  ${If} $DeleteData = 1
    DeleteRegKey HKCU "${INSTALL_KEY}"
    DeleteRegKey /ifempty HKCU "Software\rbxtools"
    RMDir /r "$APPDATA\${APP_ID}"
    RMDir /r "$LOCALAPPDATA\${APP_ID}"
  ${EndIf}
SectionEnd
