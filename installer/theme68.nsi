; theme68 Windows Installer (NSIS 3.x)
; Builds a per-user Windows installer without requiring UAC elevation.

!include "MUI2.nsh"

!define APP_NAME "theme68"
!define APP_VERSION "0.1.0"
!define APP_PUBLISHER "theme68 Contributors"
!define APP_URL "https://github.com/PRN-6/theme68"
!define UNINSTALL_KEY "Software\Microsoft\Windows\CurrentVersion\Uninstall\${APP_NAME}"
!define RUN_KEY "Software\Microsoft\Windows\CurrentVersion\Run"
!define WEBVIEW2_CLIENT "{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}"

Name "${APP_NAME} ${APP_VERSION}"
OutFile "output\theme68-${APP_VERSION}-setup-x64.exe"
InstallDir "$LOCALAPPDATA\Programs\${APP_NAME}"
InstallDirRegKey HKCU "Software\${APP_NAME}" "InstallDir"
RequestExecutionLevel user
SetCompressor /SOLID lzma

!define MUI_ICON "..\assets\icons\theme68.ico"
!define MUI_UNICON "..\assets\icons\theme68.ico"
!define MUI_ABORTWARNING

!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_LICENSE "..\LICENSE"
!insertmacro MUI_PAGE_DIRECTORY
!insertmacro MUI_PAGE_COMPONENTS
!insertmacro MUI_PAGE_INSTFILES
!define MUI_FINISHPAGE_RUN "$INSTDIR\theme68-core.exe"
!define MUI_FINISHPAGE_RUN_TEXT "Start theme68 silently in system tray"
!insertmacro MUI_PAGE_FINISH

!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES

!insertmacro MUI_LANGUAGE "English"

!macro CheckBinaryClosed NAME
  IfFileExists "$INSTDIR\${NAME}" 0 done_${NAME}
  check_${NAME}:
  System::Call 'kernel32::CreateFileW(w "$INSTDIR\${NAME}", i 0x40000000, i 0, p 0, i 3, i 0, p 0) p.r0'
  StrCmp $0 -1 0 available_${NAME}
  MessageBox MB_RETRYCANCEL|MB_ICONEXCLAMATION "Close the theme68 dashboard and choose Exit theme68 in the tray, then retry. Setup needs exclusive access to ${NAME}." /SD IDCANCEL IDRETRY check_${NAME}
  Abort
  available_${NAME}:
  System::Call 'kernel32::CloseHandle(p r0)'
  done_${NAME}:
!macroend

Section "theme68 Core & Dashboard (Required)" SecMain
  SectionIn RO
  SetOutPath "$INSTDIR"

  ; Check for Microsoft Edge WebView2 Runtime (required by theme68-ui.exe)
  ReadRegStr $0 HKLM "SOFTWARE\WOW6432Node\Microsoft\EdgeUpdate\Clients\${WEBVIEW2_CLIENT}" "pv"
  ${If} $0 == ""
    ReadRegStr $0 HKCU "Software\Microsoft\EdgeUpdate\Clients\${WEBVIEW2_CLIENT}" "pv"
  ${EndIf}
  ${If} $0 == ""
    MessageBox MB_OK|MB_ICONINFORMATION "Microsoft Edge WebView2 Runtime was not detected. theme68-core will work in the tray, and you can install Evergreen WebView2 from Microsoft to open the dashboard."
  ${EndIf}

  !insertmacro CheckBinaryClosed "theme68-ui.exe"
  !insertmacro CheckBinaryClosed "theme68-core.exe"

  File "..\target\release\theme68-core.exe"
  File "..\target\release\theme68-ui.exe"
  File "..\README.md"
  File "..\LICENSE"

  SetOutPath "$INSTDIR\assets"
  File /r "..\assets\themes"
  File /r "..\assets\characters"
  File /r "..\assets\wallpapers"
  File /r "..\assets\icons"

  WriteRegStr HKCU "Software\${APP_NAME}" "InstallDir" "$INSTDIR"
  WriteRegStr HKCU "${UNINSTALL_KEY}" "DisplayName" "${APP_NAME} — Windows Personalization Engine"
  WriteRegStr HKCU "${UNINSTALL_KEY}" "DisplayVersion" "${APP_VERSION}"
  WriteRegStr HKCU "${UNINSTALL_KEY}" "Publisher" "${APP_PUBLISHER}"
  WriteRegStr HKCU "${UNINSTALL_KEY}" "URLInfoAbout" "${APP_URL}"
  WriteRegStr HKCU "${UNINSTALL_KEY}" "DisplayIcon" "$INSTDIR\assets\icons\theme68.ico"
  WriteRegStr HKCU "${UNINSTALL_KEY}" "UninstallString" '"$INSTDIR\Uninstall.exe"'
  WriteRegDWORD HKCU "${UNINSTALL_KEY}" "NoModify" 1
  WriteRegDWORD HKCU "${UNINSTALL_KEY}" "NoRepair" 1

  WriteUninstaller "$INSTDIR\Uninstall.exe"
SectionEnd

Section "Start Menu Shortcuts" SecStartMenu
  CreateDirectory "$SMPROGRAMS\${APP_NAME}"
  CreateShortcut "$SMPROGRAMS\${APP_NAME}\theme68 Dashboard.lnk" "$INSTDIR\theme68-ui.exe" "" "$INSTDIR\assets\icons\theme68.ico"
  CreateShortcut "$SMPROGRAMS\${APP_NAME}\theme68 Background Engine.lnk" "$INSTDIR\theme68-core.exe" "" "$INSTDIR\assets\icons\theme68.ico"
  CreateShortcut "$SMPROGRAMS\${APP_NAME}\Uninstall theme68.lnk" "$INSTDIR\Uninstall.exe"
SectionEnd

Section /o "Desktop Shortcut" SecDesktop
  CreateShortcut "$DESKTOP\theme68.lnk" "$INSTDIR\theme68-ui.exe" "" "$INSTDIR\assets\icons\theme68.ico"
SectionEnd

Section /o "Start the background engine at sign-in"
  WriteRegStr HKCU "${RUN_KEY}" "theme68" '"$INSTDIR\theme68-core.exe" --startup'
SectionEnd

Section "Uninstall"
  !insertmacro CheckBinaryClosed "theme68-ui.exe"
  !insertmacro CheckBinaryClosed "theme68-core.exe"

  ; Always remove startup registration on uninstall
  ReadRegStr $1 HKCU "${RUN_KEY}" "theme68"
  ${If} $1 == '"$INSTDIR\theme68-core.exe" --startup'
  ${OrIf} $1 == '"$INSTDIR\theme68-core.exe" --startup --open-dashboard'
    DeleteRegValue HKCU "${RUN_KEY}" "theme68"
  ${EndIf}

  ; Offer restoration of Windows settings recorded in theme68's restoration journal
  MessageBox MB_YESNO|MB_ICONQUESTION "Restore original Windows wallpaper, appearance, cursor, and sound settings modified by theme68?" IDNO SkipRestore
    ExecWait '"$INSTDIR\theme68-core.exe" --restore-defaults-and-exit'
  SkipRestore:

  ; Allow users to retain or remove personal theme packs and configuration
  MessageBox MB_YESNO|MB_ICONQUESTION "Keep your personal theme packs and configuration in $LOCALAPPDATA\theme68?" IDYES KeepUserData
    RMDir /r "$LOCALAPPDATA\theme68"
  KeepUserData:

  Delete "$DESKTOP\theme68.lnk"
  Delete "$SMPROGRAMS\${APP_NAME}\theme68 Dashboard.lnk"
  Delete "$SMPROGRAMS\${APP_NAME}\theme68 Background Engine.lnk"
  Delete "$SMPROGRAMS\${APP_NAME}\Uninstall theme68.lnk"
  RMDir "$SMPROGRAMS\${APP_NAME}"
  Delete "$INSTDIR\assets\characters\pixel-fox.png"
  Delete "$INSTDIR\assets\icons\theme68.ico"
  Delete "$INSTDIR\assets\icons\theme68.png"
  Delete "$INSTDIR\assets\themes\ash-monochrome\assets\arrow.cur"
  Delete "$INSTDIR\assets\themes\ash-monochrome\assets\wallpaper.png"
  Delete "$INSTDIR\assets\themes\ash-monochrome\theme.json"
  Delete "$INSTDIR\assets\themes\ash-monochrome.theme68"
  Delete "$INSTDIR\assets\themes\cyber-slate\assets\arrow.cur"
  Delete "$INSTDIR\assets\themes\cyber-slate\assets\notify.wav"
  Delete "$INSTDIR\assets\themes\cyber-slate\assets\wallpaper.png"
  Delete "$INSTDIR\assets\themes\cyber-slate\theme.json"
  Delete "$INSTDIR\assets\themes\cyber-slate.theme68"
  Delete "$INSTDIR\assets\themes\nord-midnight\assets\notify.wav"
  Delete "$INSTDIR\assets\themes\nord-midnight\assets\wallpaper.png"
  Delete "$INSTDIR\assets\themes\nord-midnight\theme.json"
  Delete "$INSTDIR\assets\themes\nord-midnight.theme68"
  Delete "$INSTDIR\assets\themes\solar-daylight\assets\wallpaper.png"
  Delete "$INSTDIR\assets\themes\solar-daylight\theme.json"
  Delete "$INSTDIR\assets\themes\solar-daylight.theme68"
  Delete "$INSTDIR\assets\wallpapers\ash-monochrome.png"
  Delete "$INSTDIR\assets\wallpapers\cyber-slate.png"
  Delete "$INSTDIR\assets\wallpapers\nord-midnight.png"
  Delete "$INSTDIR\assets\wallpapers\solar-daylight.png"
  RMDir "$INSTDIR\assets\themes\ash-monochrome\assets"
  RMDir "$INSTDIR\assets\themes\cyber-slate\assets"
  RMDir "$INSTDIR\assets\themes\nord-midnight\assets"
  RMDir "$INSTDIR\assets\themes\solar-daylight\assets"
  RMDir "$INSTDIR\assets\themes\ash-monochrome"
  RMDir "$INSTDIR\assets\themes\cyber-slate"
  RMDir "$INSTDIR\assets\themes\nord-midnight"
  RMDir "$INSTDIR\assets\themes\solar-daylight"
  RMDir "$INSTDIR\assets\characters"
  RMDir "$INSTDIR\assets\icons"
  RMDir "$INSTDIR\assets\themes"
  RMDir "$INSTDIR\assets\wallpapers"
  RMDir "$INSTDIR\assets"
  Delete "$INSTDIR\theme68-core.exe"
  Delete "$INSTDIR\theme68-ui.exe"
  Delete "$INSTDIR\README.md"
  Delete "$INSTDIR\LICENSE"
  Delete "$INSTDIR\Uninstall.exe"
  RMDir "$INSTDIR"

  DeleteRegKey HKCU "${UNINSTALL_KEY}"
  DeleteRegKey HKCU "Software\${APP_NAME}"
SectionEnd
