# 한로로 바탕화면 위젯

Windows 10/11 x64 바탕화면 위젯. 바탕화면 위젯과 간편한 파란색 설정창을 제공하고, 내부 처리와 Windows 연동은 Rust로 실행합니다. 설치 파일에 필요한 구성 요소가 포함되어 있습니다.

- Apple Music Windows 앱·Spotify·SoundCloud의 곡명, 커버, 재생 제어
- 기존 시계, 메모, 달력, 일정·할 일, 사진, 집중 타이머
- 한로로 음반 정보와 직접 선택한 미디어 파일의 위젯 내부 재생
- 사진 순환·전환과 영상 배경, 캐릭터 걷기·끌기, 사진 액자 배치
- 시스템 정보, 출력 소리 비주얼라이저, 자동 업데이트

## 실행

[최신 설치 파일](https://github.com/kimars/hanroro-desktop-widget/releases/latest)

트레이 아이콘이나 위젯의 설정 버튼에서 설정을 엽니다. Apple Music은 Windows 앱에서 로그인·구독을 설정하고 한 곡을 재생한 뒤 음악 연결 목록에서 선택합니다. 한로로 목록의 직접 재생에는 사용자가 선택한 음원·영상 파일을 사용합니다.

기존 `%LOCALAPPDATA%\Mars\HanroroDesktop` 설정을 이어 씁니다. `settings.before-rust.json`의 이전 배치를 한 번 복구하면서 최근 메모·사진·할 일·음악 연결은 유지합니다. 복구 전 Rust 설정은 `settings.before-ui-restore.json`에 보관합니다.

오류 기록은 같은 폴더의 `app.log`에 저장합니다.

## 빌드

Rust stable MSVC, Windows SDK, Qt 6.8.3 MSVC x64 (Qt Quick, Widgets, UiTools, Multimedia), NSIS가 필요합니다. `qmake`를 PATH에 추가하고 `QT_ROOT_DIR`을 Qt 설치 경로로 지정합니다.

```powershell
cargo test --lib --release --locked
./distribution/rust/build.ps1
```

앱 코드는 `src/`, 기존 UI는 `qml/`과 `ui/`, 설치·배포 코드는 `distribution/rust/`에 있습니다. Qt는 공유 라이브러리로 연결하며 라이선스와 소스 위치는 THIRD_PARTY.md에 기록합니다. Python 실행 환경은 포함하지 않습니다.
