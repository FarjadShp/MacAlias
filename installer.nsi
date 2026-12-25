Unicode true
Name "MacAlias"
OutFile "MacAlias-Setup.exe"
Icon "assets/app.ico"
UninstallIcon "assets/app.ico"
RequestExecutionLevel user
InstallDir "$LOCALAPPDATA\Programs\MacAlias"
!define U "Software\Microsoft\Windows\CurrentVersion\Uninstall\MacAlias"
InstallDirRegKey HKCU "${U}" "InstallLocation"
Page directory
Page instfiles
UninstPage uninstConfirm
UninstPage instfiles
Section
 nsExec::Exec 'taskkill /f /im MacAlias.exe'
 SetOutPath $INSTDIR
 File "MacAlias.exe"
 File "README.md"
 WriteUninstaller "$INSTDIR\Uninstall.exe"
 CreateShortcut "$SMPROGRAMS\MacAlias.lnk" "$INSTDIR\MacAlias.exe"
 WriteRegStr HKCU "${U}" "DisplayName" "MacAlias"
 WriteRegStr HKCU "${U}" "InstallLocation" "$INSTDIR"
 WriteRegStr HKCU "${U}" "DisplayIcon" "$INSTDIR\MacAlias.exe"
 WriteRegStr HKCU "${U}" "Publisher" "FarjadShp (Ali)"
 WriteRegStr HKCU "${U}" "DisplayVersion" "1.4.0"
 WriteRegStr HKCU "${U}" "UninstallString" '"$INSTDIR\Uninstall.exe"'
 ExecWait '"$INSTDIR\MacAlias.exe" --register'
 Exec '"$INSTDIR\MacAlias.exe" --watch'
SectionEnd
Section Uninstall
 nsExec::Exec 'taskkill /f /im MacAlias.exe'
 ExecWait '"$INSTDIR\MacAlias.exe" --unregister'
 Delete "$INSTDIR\MacAlias.exe"
 Delete "$INSTDIR\README.md"
 Delete "$INSTDIR\Uninstall.exe"
 RMDir $INSTDIR
 Delete "$SMPROGRAMS\MacAlias.lnk"
 DeleteRegKey HKCU "${U}"
SectionEnd
