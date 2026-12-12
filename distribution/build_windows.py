import shutil
"""Reproducible per-user runtime and installer build on Windows CI."""
from pathlib import Path
import hashlib,subprocess,sys,urllib.request,zipfile,os
ROOT=Path(__file__).resolve().parents[1];sys.path.insert(0,str(ROOT))
WORK=ROOT/'build-ci';RUNTIME=WORK/'python';PAYLOAD=WORK/'HanroroWidget'
if sys.platform!='win32':raise SystemExit('Windows build required')
required=[ROOT/'assets/ui/update-character.png',ROOT/'assets/loop.mp4',*[ROOT/'assets/photos'/('photo'+str(i)+'.jpg') for i in [1,2,3,4,6]]]
if not all(p.is_file() for p in required):raise SystemExit('Bundled photo/video assets are missing.')
from verify_assets import verify
print('Verified source asset hashes:',verify(ROOT/'assets'),flush=True)
WORK.mkdir(exist_ok=True);RUNTIME.mkdir(exist_ok=True)
archive=WORK/'python-embed.zip'
urllib.request.urlretrieve('https://www.python.org/ftp/python/3.12.10/python-3.12.10-embed-amd64.zip',archive)
if hashlib.sha256(archive.read_bytes()).hexdigest()!='4acbed6dd1c744b0376e3b1cf57ce906f9dc9e95e68824584c8099a63025a3c3':raise ValueError('Python runtime checksum mismatch')
with zipfile.ZipFile(archive) as z:z.extractall(RUNTIME)
(RUNTIME/'python312._pth').write_text('python312.zip\n.\nLib/site-packages\nimport site\n')
subprocess.run([sys.executable,'-m','pip','install','--only-binary=:all:','--target',str(RUNTIME/'Lib/site-packages'),'-r',str(ROOT/'requirements.txt')],check=True)
launcher=ROOT/'distribution/launcher'
from release_info import VERSION
import re
resource=(launcher/'launcher.rc').read_text(encoding='utf-8')
resource=re.sub(r'(FILEVERSION|PRODUCTVERSION) \d+,\d+,\d+,\d+',lambda m:m.group(1)+' '+VERSION.replace('.',',')+',0',resource)
resource=re.sub(r'VALUE "FileVersion", "[^"]+"',lambda m:'VALUE "FileVersion", "'+VERSION+'.0'+chr(92)+'0"',resource)
(launcher/'versioned.rc').write_text(resource,encoding='utf-8')
subprocess.run(['rc','/nologo','/fo',str(WORK/'launcher.res'),'versioned.rc'],cwd=launcher,check=True)
subprocess.run(['cl','/nologo','/utf-8','/O2','launcher.c',str(WORK/'launcher.res'),'user32.lib','/Fe:'+str(WORK/'HanroroWidget.exe'),'/link','/SUBSYSTEM:WINDOWS'],cwd=launcher,check=True)
subprocess.run(['cl','/nologo','/utf-8','/O2','close_widget.c','user32.lib','advapi32.lib','shell32.lib','ole32.lib','uuid.lib','bcrypt.lib','/Fe:CloseHanroro.exe','/link','/SUBSYSTEM:WINDOWS'],cwd=ROOT/'distribution/installer',check=True)
subprocess.run([sys.executable,str(ROOT/'distribution/package_runtime.py'),'--runtime',str(RUNTIME),'--output',str(PAYLOAD),'--launcher',str(WORK/'HanroroWidget.exe')],check=True)
subprocess.run([str(PAYLOAD/'_internal/python.exe'),'-c',"from PySide6.QtWebEngineQuick import QtWebEngineQuick; print('Packaged WebEngine Python imports passed',flush=True)"],cwd=PAYLOAD/'_internal',check=True,timeout=30)
env=os.environ.copy();env['QT_QPA_PLATFORM']='offscreen';env['QT_QUICK_BACKEND']='software'
subprocess.run([str(PAYLOAD/'한로로 바탕화면 위젯.exe'),'--smoke-run','--preview','--data-dir',str(WORK/'smoke-data')],cwd=PAYLOAD/'_internal',env=env,check=True,timeout=60)
subprocess.run([sys.executable,str(ROOT/'distribution/check_update_runtime.py'),str(PAYLOAD/'_internal/python.exe'),str(PAYLOAD/'_internal/main.py'),str(WORK/'update-probe')],check=True,timeout=85)
subprocess.run([str(PAYLOAD/'_internal/python.exe'),str(ROOT/'distribution/check_removed_dock.py'),str(PAYLOAD/'_internal')],check=True,timeout=30)
subprocess.run([str(PAYLOAD/'_internal/python.exe'),str(ROOT/'distribution/check_pet_runtime.py'),str(PAYLOAD/'_internal')],check=True,timeout=30)
subprocess.run([str(PAYLOAD/'_internal/python.exe'),str(ROOT/'distribution/check_notice_runtime.py'),str(PAYLOAD/'_internal')],check=True,timeout=30)
subprocess.run([str(PAYLOAD/'_internal/python.exe'),str(ROOT/'distribution/check_library_runtime.py'),str(PAYLOAD/'_internal')],check=True,timeout=30)
subprocess.run([str(PAYLOAD/'_internal/python.exe'),str(ROOT/'distribution/check_telemetry_runtime.py'),str(PAYLOAD/'_internal')],check=True,timeout=85)
subprocess.run([str(PAYLOAD/'_internal/python.exe'),str(ROOT/'distribution/check_clock_runtime.py'),str(PAYLOAD/'_internal')],check=True,timeout=30)
subprocess.run([str(PAYLOAD/'_internal/python.exe'),str(ROOT/'distribution/check_transition_runtime.py'),str(PAYLOAD/'_internal')],check=True,timeout=25)
cp_env=os.environ.copy();cp_env['PYTHONUTF8']='0';cp_env['PYTHONIOENCODING']='utf-8'
subprocess.run([str(PAYLOAD/'_internal/python.exe'),'-X','utf8=0',str(ROOT/'distribution/check_cp949_runtime.py'),str(PAYLOAD/'_internal')],env=cp_env,check=True,timeout=90)
import json
info_path=PAYLOAD/'build-info.json';info=json.loads(info_path.read_text(encoding='utf-8'));info.update(windows_execution_tested=True,execution_checks=['native_launcher','settings','cp949_text_default','manual_update_pythonw']);info_path.write_text(json.dumps(info,ensure_ascii=False,indent=2),encoding='utf-8')
output=ROOT/'release/HanroroWidget_Setup_x64.exe';output.parent.mkdir(exist_ok=True)
subprocess.run([sys.executable,str(ROOT/'distribution/installer/build_installer.py'),'--payload',str(PAYLOAD),'--output',str(output),'--work',str(WORK/'nsis'),'--makensis',r'C:\Program Files (x86)\NSIS\makensis.exe'],check=True)
subprocess.run([sys.executable,str(ROOT/'distribution/check_installer_runtime.py'),str(output),str(WORK/'installed-check')],check=True,timeout=150)
subprocess.run([sys.executable,str(ROOT/'distribution/release/publish.py'),'--installer',str(output)],check=True)
