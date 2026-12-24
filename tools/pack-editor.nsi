; The installer of the editor for Windows, made by tools/pack-editor.sh. For the person who starts it only, so Windows
; does not ask for the password of an administrator. It asks nothing about the network and starts nothing by itself.
Unicode true
!include MUI2.nsh

!define NAME "Bonekit Editor"
!define KEY "Software\Microsoft\Windows\CurrentVersion\Uninstall\${NAME}"

Name "${NAME}"
OutFile "${OUT}"
RequestExecutionLevel user
InstallDir "$LOCALAPPDATA\Programs\${NAME}"
InstallDirRegKey HKCU "${KEY}" "InstallLocation"
SetCompressor /SOLID lzma
VIProductVersion "${NUMBERS}"
VIAddVersionKey "ProductName" "${NAME}"
VIAddVersionKey "FileDescription" "Installs ${NAME}"
VIAddVersionKey "FileVersion" "${VERSION}"
VIAddVersionKey "ProductVersion" "${VERSION}"
VIAddVersionKey "LegalCopyright" "MIT or Apache-2.0"

!define MUI_ICON icon.ico
!define MUI_UNICON icon.ico
!define MUI_FINISHPAGE_RUN "$INSTDIR\bonekit-editor.exe"
!insertmacro MUI_PAGE_DIRECTORY
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_PAGE_FINISH
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE English

Section
	SetOutPath $INSTDIR
	; bonekit.exe gives its tools to an agent in the chat, and is found because it lies beside the editor.
	File bonekit-editor.exe
	File bonekit.exe
	; So does bonekit-ai.exe, which alone speaks with the gateway of Bonekit AI.
	File bonekit-ai.exe
	File OFL.txt
	File LUCIDE.txt
	File LOBE-ICONS.txt
	File NOTICES.txt
	WriteUninstaller "$INSTDIR\uninstall.exe"
	CreateShortcut "$SMPROGRAMS\${NAME}.lnk" "$INSTDIR\bonekit-editor.exe"
	WriteRegStr HKCU "${KEY}" "DisplayName" "${NAME}"
	WriteRegStr HKCU "${KEY}" "DisplayVersion" "${VERSION}"
	WriteRegStr HKCU "${KEY}" "DisplayIcon" "$INSTDIR\bonekit-editor.exe"
	WriteRegStr HKCU "${KEY}" "Publisher" "Bonekit"
	WriteRegStr HKCU "${KEY}" "InstallLocation" "$INSTDIR"
	WriteRegStr HKCU "${KEY}" "UninstallString" '"$INSTDIR\uninstall.exe"'
	WriteRegDWORD HKCU "${KEY}" "NoModify" 1
	WriteRegDWORD HKCU "${KEY}" "NoRepair" 1
SectionEnd

; Each file by its name, because the person may have chosen a folder with other things in it. The settings stay.
Section Uninstall
	Delete "$INSTDIR\bonekit-editor.exe"
	Delete "$INSTDIR\bonekit.exe"
	Delete "$INSTDIR\bonekit-ai.exe"
	Delete "$INSTDIR\OFL.txt"
	Delete "$INSTDIR\LUCIDE.txt"
	Delete "$INSTDIR\LOBE-ICONS.txt"
	Delete "$INSTDIR\NOTICES.txt"
	Delete "$INSTDIR\uninstall.exe"
	RMDir "$INSTDIR"
	Delete "$SMPROGRAMS\${NAME}.lnk"
	DeleteRegKey HKCU "${KEY}"
SectionEnd
