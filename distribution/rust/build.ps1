$ErrorActionPreference = 'Stop'
$root = (Resolve-Path "$PSScriptRoot/../..").Path
Set-Location $root
$version = (Get-Content Cargo.toml | Select-String '^version = "([^"]+)"' | Select-Object -First 1).Matches.Groups[1].Value
cargo build --release --locked
if ($LASTEXITCODE) { throw 'Rust build failed' }
$payload = Join-Path $root 'build-rust/payload'
New-Item -ItemType Directory -Force $payload | Out-Null
Copy-Item 'target/release/HanroroWidget.exe' "$payload/한로로 바탕화면 위젯.exe" -Force
Copy-Item 'target/release/CloseHanroro.exe' "$payload/CloseHanroro.exe" -Force
Copy-Item 'assets' "$payload/assets" -Recurse -Force
Copy-Item 'qml' "$payload/qml" -Recurse -Force
New-Item -ItemType Directory -Force "$payload/ui" | Out-Null
Copy-Item 'ui/settings.ui','ui/settings-controls.json' "$payload/ui/" -Force
New-Item -ItemType Directory -Force "$payload/licenses" | Out-Null
Copy-Item 'ui/licenses/*' "$payload/licenses/" -Force
Copy-Item 'THIRD_PARTY.md' "$payload/THIRD_PARTY.md" -Force
$exe=Join-Path $payload '한로로 바탕화면 위젯.exe'
& "$env:QT_ROOT_DIR/bin/windeployqt.exe" --release --compiler-runtime --qmldir "$root/qml" --dir "$payload" "$exe"
if ($LASTEXITCODE) { throw 'Qt runtime deployment failed' }
if (Test-Path "$env:QT_ROOT_DIR/bin/Qt6UiTools.dll") { Copy-Item "$env:QT_ROOT_DIR/bin/Qt6UiTools.dll" "$payload/Qt6UiTools.dll" -Force }
Get-ChildItem "$env:VCToolsRedistDir/x64/Microsoft.VC*.CRT/*.dll" | Copy-Item -Destination $payload -Force
$imports = & dumpbin /dependents "$payload/CloseHanroro.exe"
if ($imports -match 'Qt6.*\.dll') { throw 'Installer helper must run without Qt DLLs' }
$info = @{ name='한로로 바탕화면 위젯'; version=$version; runtime='Rust'; ui='original Qt/QML'; python=$false; qt=$true; architecture='x64' }
$info | ConvertTo-Json | Set-Content "$payload/build-info.json" -Encoding utf8
Get-ChildItem -File -Recurse $payload | ForEach-Object { $_.FullName.Substring($payload.Length+1) } | Set-Content "$payload/runtime-files.txt" -Encoding utf8NoBOM
# Run probes with only the packaged Qt runtime, not the developer SDK.
$taskQtPrefix=$env:QT_ROOT_DIR.TrimEnd('\','/')
$env:PATH=(($env:PATH -split ';') | Where-Object { -not $_.StartsWith($taskQtPrefix,[StringComparison]::OrdinalIgnoreCase) }) -join ';'
$env:QT_PLUGIN_PATH=$payload
$env:QT_QPA_PLATFORM_PLUGIN_PATH=Join-Path $payload 'platforms'
$env:QML2_IMPORT_PATH=Join-Path $payload 'qml'
$env:QML_IMPORT_PATH=Join-Path $payload 'qml'
$probe=Join-Path $root 'build-rust/probe'
New-Item -ItemType Directory -Force $probe | Out-Null
$exe=Join-Path $payload '한로로 바탕화면 위젯.exe'
$p=Start-Process $exe -ArgumentList @('--self-test','--data-dir',"`"$probe`"") -PassThru
if (-not $p.WaitForExit(15000) -or $p.ExitCode -ne 0 -or -not (Test-Path "$probe/self-test.ok")) { throw 'Rust settings self test failed' }
$media=Start-Process $exe -ArgumentList @('--media-probe','--data-dir',"`"$probe`"") -PassThru
if (-not $media.WaitForExit(15000) -or $media.ExitCode -ne 0) { throw 'Windows media session API failed' }
Write-Output 'Windows media session enumeration passed'
Add-Type @'
using System;
using System.Runtime.InteropServices;
public class WidgetNative {
 [DllImport("user32.dll", CharSet=CharSet.Unicode)] public static extern IntPtr FindWindow(string name,string title);
 [DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr window,int show);
 [StructLayout(LayoutKind.Sequential)] public struct Rect { public int Left,Top,Right,Bottom; }
 [StructLayout(LayoutKind.Sequential)] public struct Point { public int X,Y; }
 [DllImport("user32.dll")] public static extern bool GetClientRect(IntPtr window,out Rect rect);
 [DllImport("user32.dll")] public static extern bool ClientToScreen(IntPtr window,ref Point point);
 public static Rect ClientRect(IntPtr window) { Rect r; GetClientRect(window,out r); return r; }
 public static Point ClientOrigin(IntPtr window) { Point p=new Point(); ClientToScreen(window,ref p); return p; }
 public static IntPtr FindTitle(string title) { return FindWindow(null,title); }
 public static IntPtr FindClass(string name) { return FindWindow(name,null); }
}
'@
Add-Type -AssemblyName System.Drawing
$fixture=New-Object System.Drawing.Bitmap(1920,1080)
$fill=[System.Drawing.Graphics]::FromImage($fixture)
$fill.Clear([System.Drawing.Color]::FromArgb(37,69,113))
$fixture.Save((Join-Path $probe 'desktop-fixture.png'))
$fill.Dispose();$fixture.Dispose()
$seed = @{ version=4; memo='Rust migration keeps this memo'; hideDesktopIcons=$false; backgroundMode='image'; imageBackground=(Join-Path $probe 'desktop-fixture.png') }
$seed | ConvertTo-Json | Set-Content "$probe/settings.json" -Encoding utf8NoBOM
$p=Start-Process $exe -ArgumentList @('--smoke-run','--data-dir',"`"$probe`"") -PassThru
$ready=$false
for ($attempt=0;$attempt -lt 100;$attempt++) {
 $hwnd=[WidgetNative]::FindTitle('한로로 바탕화면 위젯')
 if (Test-Path "$probe/native-ready.json") { try { $native=Get-Content "$probe/native-ready.json" -Raw | ConvertFrom-Json; if ($native.verified) { $hwnd=[IntPtr]::new([long]$native.hwnd) } } catch {} }
 if ($native -and $native.verified -and -not $p.HasExited) { $ready=$true;break }
 Start-Sleep -Milliseconds 200
}
if (-not $ready) { throw "Original Qt desktop window not ready: hwnd=$hwnd exited=$($p.HasExited)" }
Start-Sleep -Milliseconds 500
$terminal=[WidgetNative]::FindClass('CASCADIA_HOSTING_WINDOW_CLASS')
if ($terminal -ne [IntPtr]::Zero) { [void][WidgetNative]::ShowWindow($terminal,6) }
$console=[WidgetNative]::FindClass('ConsoleWindowClass')
if ($console -ne [IntPtr]::Zero) { [void][WidgetNative]::ShowWindow($console,6) }
# The hosted Windows image can display its own paging-file warning at logon.
$systemProperties=[WidgetNative]::FindTitle('System Properties')
if ($systemProperties -ne [IntPtr]::Zero) { [void][WidgetNative]::ShowWindow($systemProperties,6) }
try {
 Add-Type -AssemblyName System.Drawing
 Add-Type -AssemblyName System.Windows.Forms
 $bounds=[System.Windows.Forms.Screen]::PrimaryScreen.Bounds
 $bitmap=New-Object System.Drawing.Bitmap($bounds.Width,$bounds.Height)
 $graphics=[System.Drawing.Graphics]::FromImage($bitmap)
 $graphics.CopyFromScreen($bounds.Location,[System.Drawing.Point]::Empty,$bounds.Size)
 $pixel=$bitmap.GetPixel($bounds.Width-5,20)
 $until=[DateTime]::UtcNow.AddSeconds(6)
 while (([Math]::Abs($pixel.R-37) -gt 3 -or [Math]::Abs($pixel.G-69) -gt 3 -or [Math]::Abs($pixel.B-113) -gt 3) -and [DateTime]::UtcNow -lt $until -and -not $p.HasExited) {
  Start-Sleep -Milliseconds 200
  $graphics.CopyFromScreen($bounds.Location,[System.Drawing.Point]::Empty,$bounds.Size)
  $pixel=$bitmap.GetPixel($bounds.Width-5,20)
 }
 $bitmap.Save((Join-Path $root 'build-rust/native-ui.png'))
 if ($p.HasExited -or [Math]::Abs($pixel.R-37) -gt 3 -or [Math]::Abs($pixel.G-69) -gt 3 -or [Math]::Abs($pixel.B-113) -gt 3) { throw "Desktop background is covered; pixel=$pixel expected=37,69,113" }
 Write-Output "Transparent desktop background pixel: $($pixel.ToString())"
 $client=[WidgetNative]::ClientRect($hwnd)
 $scale=[Math]::Min(($client.Right-$client.Left)/1600.0,($client.Bottom-$client.Top)/900.0)
 $origin=[WidgetNative]::ClientOrigin($hwnd)
 # Scene.qml centers its scaled 1600x900 world inside the client area.
 $offsetX=$origin.X-$bounds.X+(($client.Right-$client.Left)-1600*$scale)/2
 $offsetY=$origin.Y-$bounds.Y+(($client.Bottom-$client.Top)-900*$scale)/2
 foreach ($point in @(@(1240,90),@(1240,310),@(150,780))) {
  $card=$bitmap.GetPixel([int]($offsetX+$point[0]*$scale),[int]($offsetY+$point[1]*$scale))
  if ([Math]::Abs($card.R-37) -le 3 -and [Math]::Abs($card.G-69) -le 3 -and [Math]::Abs($card.B-113) -le 3) { throw "Widget clipped at logical $point; pixel=$card" }
 }
 Write-Output 'Right-side and bottom widgets are visible in the desktop capture'
 $graphics.Dispose();$bitmap.Dispose()
} catch { throw "Desktop render validation failed: $_" }
if (-not $p.WaitForExit(30000)) { $p.Kill();throw 'Rust UI did not quit' }
if ($p.ExitCode -ne 0 -or -not (Test-Path "$probe/smoke-result.json")) { throw 'Rust UI smoke failed' }
$smoke=Get-Content "$probe/smoke-result.json" -Raw | ConvertFrom-Json
if ($smoke.runtime -ne 'Rust' -or $smoke.catalogAlbums -lt 20 -or $smoke.ramTotal -le 0) { throw "Invalid Rust UI / metrics result: $($smoke | ConvertTo-Json)" }
if ($smoke.ui -ne 'Qt/QML' -or -not $smoke.originalUiRestored) { throw 'Original UI restoration did not run' }
if ($smoke.widgets.dock.x -ne 64 -or $smoke.widgets.calendar.y -ne 532) { throw 'Original default widget positions changed' }
$settings=Get-Content "$probe/settings.json" -Raw | ConvertFrom-Json
if ($settings.memo -ne 'Rust migration keeps this memo' -or -not (Test-Path "$probe/settings.before-rust.json")) { throw 'Legacy settings were lost' }
Write-Output "Rust native UI, actual CPU/RAM, migration and shutdown passed: $($smoke | ConvertTo-Json -Compress)"
# Reproduce the reported crash: multiple animated wallpaper rotations with the
# settings dialog open, using synthetic images and an isolated profile.
$fadeProbe=Join-Path $probe 'transitions'
New-Item -ItemType Directory -Force $fadeProbe | Out-Null
$nextFixture=Join-Path $fadeProbe 'next.png'
$fixture=New-Object System.Drawing.Bitmap(1920,1080)
$fill=[System.Drawing.Graphics]::FromImage($fixture)
$fill.Clear([System.Drawing.Color]::FromArgb(89,126,64))
$fixture.Save($nextFixture)
$fill.Dispose();$fixture.Dispose()
$fadeSeed=@{
 version=4; hideDesktopIcons=$false; backgroundMode='image'; motion=$true
 photoTransition=$true; photoTransitionMs=250; wallpaperRotation=$true
 wallpaperSlides=@(
  @{path=(Join-Path $probe 'desktop-fixture.png');seconds=3},
  @{path=$nextFixture;seconds=3}
 )
}
$fadeSeed | ConvertTo-Json -Depth 8 | Set-Content "$fadeProbe/settings.json" -Encoding utf8NoBOM
$fade=Start-Process $exe -ArgumentList @('--smoke-run','--data-dir',"`"$fadeProbe`"") -PassThru
try {
 for ($attempt=0;$attempt -lt 75 -and -not (Test-Path "$fadeProbe/native-ready.json") -and -not $fade.HasExited;$attempt++) { Start-Sleep -Milliseconds 200 }
 if ($fade.HasExited -or -not (Test-Path "$fadeProbe/native-ready.json")) { throw 'Photo transition app did not start' }
 $settingsProcess=Start-Process $exe -ArgumentList @('--data-dir',"`"$fadeProbe`"") -PassThru
 if (-not $settingsProcess.WaitForExit(10000) -or $settingsProcess.ExitCode -ne 0) { throw 'Could not open settings during photo transitions' }
 if (-not $fade.WaitForExit(30000) -or $fade.ExitCode -ne 0 -or -not (Test-Path "$fadeProbe/smoke-result.json")) {
  Get-Content "$fadeProbe/app.log" -ErrorAction SilentlyContinue
  throw 'Animated wallpaper rotation crashed'
 }
 $fadeResult=Get-Content "$fadeProbe/smoke-result.json" -Raw | ConvertFrom-Json
 if ($fadeResult.transitionsCompleted -lt 2) { throw "Animated transitions did not complete: $($fadeResult | ConvertTo-Json -Compress)" }
 $fadeLog=Get-Content "$fadeProbe/app.log" -Raw
 if ($fadeLog -notmatch 'Settings form loaded' -or $fadeLog -match 'destroyed while one of its QML signal handlers|This behavior is NOT supported') { throw 'Photo transition lifetime regression' }
 Write-Output "Animated wallpaper rotations with settings open passed; completed=$($fadeResult.transitionsCompleted)"
} finally { if (-not $fade.HasExited) { $fade.Kill() } }
# Verify real worker reconnects after a forced worker termination.
$recovery=Join-Path $root 'build-rust/recovery'
New-Item -ItemType Directory -Force $recovery | Out-Null
$p=Start-Process $exe -ArgumentList @('--data-dir',"`"$recovery`"") -PassThru
try {
 Start-Sleep -Seconds 3
 $children=Get-CimInstance Win32_Process | Where-Object { $_.ParentProcessId -eq $p.Id -and $_.CommandLine -like '*--metrics-worker*' }
 if (-not $children) { throw 'Metrics worker missing' }
 $children | ForEach-Object { Stop-Process -Id $_.ProcessId -Force }
 Start-Sleep -Seconds 3
 $fresh=Get-CimInstance Win32_Process | Where-Object { $_.ParentProcessId -eq $p.Id -and $_.CommandLine -like '*--metrics-worker*' }
 if (-not $fresh -or $fresh.ProcessId -eq $children.ProcessId) { throw 'Metrics worker did not recover' }
 $second=Start-Process $exe -ArgumentList @('--data-dir',"`"$recovery`"") -PassThru
 if (-not $second.WaitForExit(10000) -or $second.ExitCode -ne 0) { throw 'Single-instance reopen failed' }
 $quit=Start-Process $exe -ArgumentList @('--quit','--data-dir',"`"$recovery`"") -PassThru
 $quit.WaitForExit()
 if (-not $p.WaitForExit(15000)) { throw 'Cooperative shutdown failed' }
 Write-Output 'Rust worker recovery, single instance and cooperative quit passed'
} finally { if (-not $p.HasExited) { $p.Kill() } }
New-Item -ItemType Directory -Force release | Out-Null
$payload.Replace('\','/') | Set-Content 'build-rust/payload-path.txt'
$env:HANRORO_PAYLOAD=$payload
& 'C:/Program Files (x86)/NSIS/makensis.exe' /INPUTCHARSET UTF8 "/DVERSION=$version" "/DPAYLOAD=$payload" "distribution/rust/installer.nsi"
if ($LASTEXITCODE) { throw 'NSIS installer build failed' }
$installer=Join-Path $root 'release/HanroroWidget_Setup_x64.exe'
$digest=(Get-FileHash $installer -Algorithm SHA256).Hash.ToLowerInvariant()
"$digest  HanroroWidget_Setup_x64.exe" | Set-Content "$installer.sha256" -Encoding ascii
# Install to a disposable per-user folder and run the actual installed executable.
$installed=Join-Path $root 'build-rust/installed'
$p=Start-Process $installer -ArgumentList @('/S',"/D=$installed") -PassThru
if (-not $p.WaitForExit(30000) -or $p.ExitCode -ne 0) { throw 'Rust installer failed' }
$installedExe=Join-Path $installed '한로로 바탕화면 위젯.exe'
$env:QT_PLUGIN_PATH=$installed
$env:QT_QPA_PLATFORM_PLUGIN_PATH=Join-Path $installed 'platforms'
$env:QML2_IMPORT_PATH=Join-Path $installed 'qml'
$env:QML_IMPORT_PATH=Join-Path $installed 'qml'
$p=Start-Process $installedExe -ArgumentList @('--smoke-run','--data-dir',"`"$probe`"") -PassThru
if (-not $p.WaitForExit(30000) -or $p.ExitCode -ne 0) { throw 'Installed Rust executable failed' }
if (Test-Path "$installed/_internal") { throw 'Legacy Python runtime is still installed' }
Write-Output "Rust installer and installed executable passed; version=$version; bytes=$((Get-Item $installer).Length)"
