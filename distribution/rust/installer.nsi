Unicode true
!include "MUI2.nsh"
!include "LogicLib.nsh"
!include "x64.nsh"
!include "WinVer.nsh"
!include "FileFunc.nsh"
Var AutoUpdate
Name "한로로 바탕화면 위젯"
OutFile "..\..\release\HanroroWidget_Setup_x64.exe"
InstallDir "$LOCALAPPDATA\Programs\HanroroWidget"
RequestExecutionLevel user
SetCompressor /SOLID lzma
VIProductVersion "${VERSION}.0"
VIAddVersionKey /LANG=1042 "ProductName" "한로로 바탕화면 위젯"
VIAddVersionKey /LANG=1042 "FileDescription" "한로로 위젯 설치"
VIAddVersionKey /LANG=1042 "CompanyName" "마스"
VIAddVersionKey /LANG=1042 "FileVersion" "${VERSION}.0"
!define MUI_ICON "..\..\assets\icon.ico"
!define MUI_FINISHPAGE_RUN "$INSTDIR\한로로 바탕화면 위젯.exe"
!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_PAGE_FINISH
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE "Korean"
Function .onInit
 SetShellVarContext current
 ${GetParameters} $0
 ClearErrors
 ${GetOptions} $0 "/AUTOUPDATE" $1
 ${IfNot} ${Errors}
  StrCpy $AutoUpdate 1
 ${EndIf}
 System::Call 'kernel32::CreateMutexW(p 0, i 0, w "Local\MarsHanroroWidgetSetup") p .r0 ?e'
 Pop $1
 ${If} $1 = 183
  MessageBox MB_OK "다른 설치 또는 제거 작업을 먼저 마쳐주세요." /SD IDOK
  Abort
 ${EndIf}
 ${IfNot} ${RunningX64}
  MessageBox MB_OK "Windows 64비트 환경이 필요합니다."
  Abort
 ${EndIf}
 ${IfNot} ${AtLeastWin10}
  MessageBox MB_OK "Windows 10 이상이 필요합니다."
  Abort
 ${EndIf}
FunctionEnd
Section "위젯"
 InitPluginsDir
 SetOutPath "$PLUGINSDIR"
 File /nonfatal "${PAYLOAD}\vcruntime*.dll"
 File /nonfatal "${PAYLOAD}\msvcp*.dll"
 File /oname=CloseHanroro.exe "${PAYLOAD}\CloseHanroro.exe"
 ExecWait '"$PLUGINSDIR\CloseHanroro.exe" --close-installed' $0
 ${If} $0 != 0
  MessageBox MB_OK "위젯을 종료한 뒤 다시 설치해주세요." /SD IDOK
  Abort
 ${EndIf}
 SetOutPath "$INSTDIR"
 File /r "${PAYLOAD}\*.*"
 RMDir /r "$INSTDIR\assets\furniture"
 Delete "$INSTDIR\assets\pet\seated.png"
 Delete "$INSTDIR\assets\ui\update-character.png"
 ; Only the owned runtime directory is retired. User data is stored elsewhere.
 IfFileExists "$INSTDIR\installation-manifest.json" 0 +3
  RMDir /r "$INSTDIR\_internal"
  Delete "$INSTDIR\installation-manifest.json"
 WriteUninstaller "$INSTDIR\Uninstall.exe"
 WriteRegStr HKCU "Software\Mars\HanroroWidget" "InstallDir" "$INSTDIR"
 WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\HanroroWidget" "DisplayName" "한로로 바탕화면 위젯"
 WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\HanroroWidget" "DisplayVersion" "${VERSION}"
 WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\HanroroWidget" "Publisher" "마스"
 WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\HanroroWidget" "UninstallString" '"$INSTDIR\Uninstall.exe"'
 CreateDirectory "$SMPROGRAMS\한로로 바탕화면 위젯"
 CreateShortcut "$SMPROGRAMS\한로로 바탕화면 위젯\한로로 바탕화면 위젯.lnk" "$INSTDIR\한로로 바탕화면 위젯.exe"
 CreateShortcut "$DESKTOP\한로로 바탕화면 위젯.lnk" "$INSTDIR\한로로 바탕화면 위젯.exe"
 ReadRegStr $0 HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "HanroroDesktop"
 ${If} $0 != ""
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "HanroroDesktop" '"$INSTDIR\한로로 바탕화면 위젯.exe"'
 ${EndIf}
SectionEnd
Function .onInstSuccess
 ${If} $AutoUpdate = 1
  ExecShell "open" "$INSTDIR\한로로 바탕화면 위젯.exe"
 ${EndIf}
FunctionEnd
Section "Uninstall"
 SetShellVarContext current
 ExecWait '"$INSTDIR\CloseHanroro.exe"' $0
 ${If} $0 != 0
  MessageBox MB_OK "위젯을 종료한 뒤 제거해주세요."
  Abort
 ${EndIf}
 Delete "$INSTDIR\한로로 바탕화면 위젯.exe"
 Delete "$INSTDIR\CloseHanroro.exe"
 Delete "$INSTDIR\Qt6*.dll"
 Delete "$INSTDIR\avcodec-*.dll"
 Delete "$INSTDIR\avformat-*.dll"
 Delete "$INSTDIR\avutil-*.dll"
 Delete "$INSTDIR\swresample-*.dll"
 Delete "$INSTDIR\swscale-*.dll"
 Delete "$INSTDIR\d3dcompiler_47.dll"
 Delete "$INSTDIR\opengl32sw.dll"
 Delete "$INSTDIR\vc_redist.x64.exe"
 Delete "$INSTDIR\vcruntime*.dll"
 Delete "$INSTDIR\msvcp*.dll"
 Delete "$INSTDIR\concrt*.dll"
 Delete "$INSTDIR\vccorlib*.dll"
 Delete "$INSTDIR\runtime-files.txt"
 RMDir /r "$INSTDIR\qml"
 RMDir /r "$INSTDIR\ui"
 RMDir /r "$INSTDIR\platforms"
 RMDir /r "$INSTDIR\imageformats"
 RMDir /r "$INSTDIR\iconengines"
 RMDir /r "$INSTDIR\networkinformation"
 RMDir /r "$INSTDIR\tls"
 RMDir /r "$INSTDIR\multimedia"
 RMDir /r "$INSTDIR\styles"
 RMDir /r "$INSTDIR\translations"
 Delete "$INSTDIR\build-info.json"
 Delete "$INSTDIR\THIRD_PARTY.md"
 RMDir /r "$INSTDIR\licenses"
 RMDir /r "$INSTDIR\assets"
 Delete "$INSTDIR\Uninstall.exe"
 RMDir "$INSTDIR"
 Delete "$DESKTOP\한로로 바탕화면 위젯.lnk"
 Delete "$SMPROGRAMS\한로로 바탕화면 위젯\한로로 바탕화면 위젯.lnk"
 RMDir "$SMPROGRAMS\한로로 바탕화면 위젯"
 DeleteRegKey HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\HanroroWidget"
 DeleteRegKey HKCU "Software\Mars\HanroroWidget"
 DeleteRegValue HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "HanroroDesktop"
SectionEnd
