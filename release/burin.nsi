; The Windows installer: Burin in the person's own programs folder (no administrator needed),
; in the Start menu, opening .burin files on a double click, and removed from Windows' list of
; programs. Made by release/build.sh with NSIS:
;   makensis -DVERSION=<version> -DEXE=<burin.exe> -DNOTICES=<THIRD-PARTY.txt> -DOUT=<installer.exe> release/burin.nsi
; The program it installs can update itself (see src/ui/update/install.rs).

Unicode true
SetCompressor /SOLID lzma
RequestExecutionLevel user
!include "MUI2.nsh"

Name "Burin ${VERSION}"
OutFile "${OUT}"
InstallDir "$LOCALAPPDATA\Programs\Burin"
InstallDirRegKey HKCU "Software\Burin" "InstallDir"
!define MUI_ICON "burin.ico"
!define MUI_UNICON "burin.ico"
!define MUI_FINISHPAGE_RUN "$INSTDIR\burin.exe"
!define UNINSTALL_KEY "Software\Microsoft\Windows\CurrentVersion\Uninstall\Burin"

!insertmacro MUI_PAGE_DIRECTORY
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_PAGE_FINISH
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE "English"
!insertmacro MUI_LANGUAGE "French"

LangString ProjectName ${LANG_ENGLISH} "Burin project"
LangString ProjectName ${LANG_FRENCH} "Projet Burin"

Section "Burin"
    SetOutPath "$INSTDIR"
    File "/oname=burin.exe" "${EXE}"
    File "/oname=THIRD-PARTY.txt" "${NOTICES}"
    WriteUninstaller "$INSTDIR\uninstall.exe"
    CreateShortCut "$SMPROGRAMS\Burin.lnk" "$INSTDIR\burin.exe"
    WriteRegStr HKCU "Software\Burin" "InstallDir" "$INSTDIR"
    ; .burin files open in Burin.
    WriteRegStr HKCU "Software\Classes\.burin" "" "Burin.Project"
    WriteRegStr HKCU "Software\Classes\Burin.Project" "" "$(ProjectName)"
    WriteRegStr HKCU "Software\Classes\Burin.Project\DefaultIcon" "" "$INSTDIR\burin.exe,0"
    WriteRegStr HKCU "Software\Classes\Burin.Project\shell\open\command" "" '"$INSTDIR\burin.exe" "%1"'
    ; In Windows' list of programs, to remove it like any other.
    WriteRegStr HKCU "${UNINSTALL_KEY}" "DisplayName" "Burin"
    WriteRegStr HKCU "${UNINSTALL_KEY}" "DisplayVersion" "${VERSION}"
    WriteRegStr HKCU "${UNINSTALL_KEY}" "DisplayIcon" "$INSTDIR\burin.exe,0"
    WriteRegStr HKCU "${UNINSTALL_KEY}" "InstallLocation" "$INSTDIR"
    WriteRegStr HKCU "${UNINSTALL_KEY}" "UninstallString" '"$INSTDIR\uninstall.exe"'
    WriteRegDWORD HKCU "${UNINSTALL_KEY}" "NoModify" 1
    WriteRegDWORD HKCU "${UNINSTALL_KEY}" "NoRepair" 1
    ; Explorer shows the new file icon at once.
    System::Call 'shell32::SHChangeNotify(i 0x08000000, i 0, p 0, p 0)'
SectionEnd

Section "Uninstall"
    Delete "$INSTDIR\burin.exe"
    Delete "$INSTDIR\burin.exe.old"
    Delete "$INSTDIR\burin.exe.download"
    Delete "$INSTDIR\THIRD-PARTY.txt"
    Delete "$INSTDIR\uninstall.exe"
    RMDir "$INSTDIR"
    Delete "$SMPROGRAMS\Burin.lnk"
    DeleteRegKey HKCU "Software\Classes\Burin.Project"
    ReadRegStr $0 HKCU "Software\Classes\.burin" ""
    StrCmp $0 "Burin.Project" 0 +2
        DeleteRegKey HKCU "Software\Classes\.burin"
    DeleteRegKey HKCU "${UNINSTALL_KEY}"
    DeleteRegKey HKCU "Software\Burin"
    System::Call 'shell32::SHChangeNotify(i 0x08000000, i 0, p 0, p 0)'
SectionEnd
