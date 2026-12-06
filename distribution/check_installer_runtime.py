"""Install the final setup and launch the actual installed EXE, not internal main.py."""
import json,os,subprocess,sys,shutil
from pathlib import Path
setup=Path(sys.argv[1]).resolve();root=Path(sys.argv[2]).resolve();root.mkdir(parents=True,exist_ok=True)
install=root/'설치 경로';data=root/'사용자 설정'
subprocess.run(subprocess.list2cmdline([str(setup),'/S'])+' /D='+str(install),check=True,timeout=60)
exe=install/'한로로 바탕화면 위젯.exe';assert exe.is_file();assert (install/'_internal/switch_instance.py').is_file()
manifest=json.loads((install/'installation-manifest.json').read_text(encoding='utf-8'))
import pefile
image=pefile.PE(str(exe));info=image.VS_FIXEDFILEINFO[0];actual='.'.join(map(str,[info.FileVersionMS>>16,info.FileVersionMS&65535,info.FileVersionLS>>16]));assert actual==manifest['version'],(actual,manifest['version']);image.close()
env=os.environ.copy();env['PYTHONUTF8']='0';env['QT_QPA_PLATFORM']='offscreen';env['QT_QUICK_BACKEND']='software'
result=subprocess.run([str(exe),'--smoke-run','--preview','--data-dir',str(data)],env=env,timeout=45)
if result.returncode:
    log=data/'app.log';raise RuntimeError('Installed EXE failed '+str(result.returncode)+' '+(log.read_text(encoding='utf-8')[-2000:] if log.exists() else 'no app.log'))
assert 'version='+manifest['version'] in (data/'app.log').read_text(encoding='utf-8')
print('Final setup installed; actual installed EXE and settings startup passed; file version='+actual,flush=True)

# Re-open through the same installed EXE while the real app is already running.
import hashlib,time
profile=root/'single-instance 설정'
first=subprocess.Popen([str(exe),'--preview','--data-dir',str(profile)],env=env)
channel='hanroro-'+hashlib.sha256(str(profile).encode()).hexdigest()[:16]
def quit_fixture():
    code="from PySide6.QtCore import QCoreApplication;from PySide6.QtNetwork import QLocalSocket;import sys;a=QCoreApplication([]);s=QLocalSocket();s.connectToServer(sys.argv[1]);ok=s.waitForConnected(1500);s.write(b'quit') if ok else None;s.waitForBytesWritten(1000) if ok else None"
    subprocess.run([str(install/'_internal/python.exe'),'-c',code,channel],env=env,check=True,timeout=5)
try:
    until=time.monotonic()+20
    while time.monotonic()<until:
        log=profile/'app.log'
        if log.exists() and 'Startup stage: entering event loop' in log.read_text(encoding='utf-8'):break
        if first.poll() is not None:raise RuntimeError('Installed EXE exited during normal startup')
        time.sleep(.1)
    else:raise RuntimeError('Normal installed startup did not become ready')
    subprocess.run([str(exe),'--preview','--data-dir',str(profile)],env=env,check=True,timeout=20)
    assert first.poll() is None
    quit_fixture();assert first.wait(timeout=15)==0
    print('Installed EXE: normal startup, same-profile second launch, settings reopen and cooperative quit passed.',flush=True)
except Exception:
    for name in ['app.log','hang.log']:
        path=profile/name
        if path.exists():print(name+':\n'+path.read_text(encoding='utf-8')[-8000:],flush=True)
    raise
finally:
    if first.poll() is None:
        quit_fixture()
        try:first.wait(timeout=10)
        except subprocess.TimeoutExpired:first.terminate()
