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

; Everything is unpacked beside the old files first. Then each takes its place, the editor last, so an installer that is
; broken off leaves an editor that starts. A program that still runs cannot be written over, but it can be moved away.
!define NEW "$INSTDIR\bonekit-new"
!define OLD "$INSTDIR\bonekit-old"
!macro EACH DO
	; bonekit.exe gives its tools to an agent in the chat, and is found because it lies beside the editor. So is
	; bonekit-ai.exe, which alone opens the network. update.txt says that this installer has put the editor there.
	!insertmacro ${DO} bonekit.exe
	!insertmacro ${DO} bonekit-ai.exe
	!insertmacro ${DO} OFL.txt
	!insertmacro ${DO} LUCIDE.txt
	!insertmacro ${DO} LOBE-ICONS.txt
	!insertmacro ${DO} NOTICES.txt
	!insertmacro ${DO} update.txt
	!insertmacro ${DO} uninstall.exe
	!insertmacro ${DO} bonekit-editor.exe
!macroend
; 9: over what is there, and not before it is on the disk. $0 is 0 when it does not work.
!macro OVER FROM TO
	System::Call 'kernel32::MoveFileExW(w "${FROM}", w "${TO}", i 9) i .r0'
!macroend
!macro KEEP FILE
	IfFileExists "$INSTDIR\${FILE}" 0 +2
		CopyFiles /SILENT "$INSTDIR\${FILE}" "${OLD}\${FILE}"
!macroend
!macro TAKE FILE
	!insertmacro TAKE_ONCE "${FILE}" ${__COUNTER__}
!macroend
!macro TAKE_ONCE FILE ID
	; A scanner may look at a new file for a moment.
	StrCpy $1 20
	again_${ID}:
		!insertmacro OVER "${NEW}\${FILE}" "$INSTDIR\${FILE}"
		StrCmp $0 0 0 done_${ID}
		Rename "$INSTDIR\${FILE}" "${OLD}\${FILE}.$1"
		!insertmacro OVER "${NEW}\${FILE}" "$INSTDIR\${FILE}"
		StrCmp $0 0 0 done_${ID}
		IfFileExists "$INSTDIR\${FILE}" +2
			Rename "${OLD}\${FILE}.$1" "$INSTDIR\${FILE}"
		Sleep 250
		IntOp $1 $1 - 1
		StrCmp $1 0 back again_${ID}
	done_${ID}:
!macroend
!macro GIVE_BACK FILE
	!insertmacro OVER "${OLD}\${FILE}" "$INSTDIR\${FILE}"
!macroend

; Also when there was no room to unpack it.
Function .onInstFailed
	SetOutPath $INSTDIR
	RMDir /r "${NEW}"
	RMDir /r "${OLD}"
FunctionEnd

Section
	RMDir /r "${NEW}"
	RMDir /r "${OLD}"
	CreateDirectory "${OLD}"
	SetOutPath "${NEW}"
	ClearErrors
	File bonekit-editor.exe
	File bonekit.exe
	File bonekit-ai.exe
	File OFL.txt
	File LUCIDE.txt
	File LOBE-ICONS.txt
	File NOTICES.txt
	File update.txt
	WriteUninstaller "${NEW}\uninstall.exe"
	!insertmacro EACH KEEP
	IfErrors failed
	!insertmacro EACH TAKE
	Goto taken
	back:
		!insertmacro EACH GIVE_BACK
	failed:
		SetErrorLevel 3
		Abort "The files cannot be written. Close Bonekit Editor, or make some room on the disk, and try again."
	taken:
	SetOutPath $INSTDIR
	RMDir /r "${NEW}"
	; What still runs from there goes with the next installer, or with the uninstaller.
	RMDir /r "${OLD}"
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
	Delete "$INSTDIR\update.txt"
	Delete "$INSTDIR\uninstall.exe"
	RMDir /r "$INSTDIR\bonekit-new"
	RMDir /r "$INSTDIR\bonekit-old"
	RMDir "$INSTDIR"
	Delete "$SMPROGRAMS\${NAME}.lnk"
	DeleteRegKey HKCU "${KEY}"
SectionEnd
