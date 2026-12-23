# 한로로 바탕화면 위젯

Windows 10/11 x64 바탕화면 위젯. Rust로 실행하며 Python·Qt 설치가 필요하지 않습니다.

- Apple Music Windows 앱·Spotify·SoundCloud의 곡명, 커버, 재생 제어
- 시계, 직접 입력 메모, 달력, 일정과 할 일, 사진, 집중 타이머
- 한로로 음반 정보와 공식 영상의 위젯 내부 재생
- 사진 순환과 영상 배경, 캐릭터 걷기·끌기, 가구 배치
- 시스템 정보와 실제 출력 소리 비주얼라이저, 자동 업데이트

## 실행

[최신 설치 파일](https://github.com/kimars/hanroro-desktop-widget/releases/latest)

설정은 트레이 아이콘 또는 위젯의 설정 버튼에서 엽니다. Apple Music은 Windows 앱에서 한 곡을 재생한 뒤 음악 연동 목록에서 선택합니다. 계정 인증·구독은 Apple Music 앱이 담당합니다.

기존 `%LOCALAPPDATA%\Mars\HanroroDesktop` 설정을 이어 씁니다. 최초 전환 시 `settings.before-rust.json`에 원본 설정을 보관하며 메모·사진·배치는 유지합니다.

## 빌드

Rust stable MSVC, Windows SDK와 NSIS가 필요합니다.

```powershell
cargo test --lib --release --locked
./distribution/rust/build.ps1
```

앱 코드는 `src/`, 설치·배포 코드는 `distribution/rust/`에 있습니다. 공식 영상은 Windows WebView2를 사용합니다. 음원 파일을 다운로드하거나 복제하지 않습니다.
