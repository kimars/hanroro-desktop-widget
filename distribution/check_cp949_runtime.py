"""Korean Windows locale, UTF-8 mode OFF, and the real settings/manual-check path."""
import locale,os,sys,tempfile,time
from pathlib import Path
from types import SimpleNamespace
core=Path(sys.argv[1]).resolve();sys.path.insert(0,str(core));os.environ['QT_QPA_PLATFORM']='offscreen';os.environ['QT_QUICK_BACKEND']='software'
assert not sys.flags.utf8_mode
# GitHub's Windows image has an English system ACP. Reproduce the failing
# default text decoder explicitly without changing the runner's system locale.
locale.setlocale(locale.LC_ALL,'Korean_Korea.949')
original_read=Path.read_text
def cp949_read(path,encoding=None,errors=None):return original_read(path,encoding=encoding or 'cp949',errors=errors)
Path.read_text=cp949_read
from PySide6.QtWidgets import QApplication
from main import Program
app=QApplication([])
with tempfile.TemporaryDirectory(prefix='한로로-') as directory:
    p=Program(app,SimpleNamespace(data_dir=directory,render=None,smoke_run=False,preview=True))
    try:
        p.settings(9);panel=p.bridge._settings;assert panel.memo is not None
        import updater
        updater.VERSION='0.0.0'
        u=p.bridge.updates;original_python=sys.executable;sys.executable=str(core/'pythonw.exe')
        try:u.probe();u.check()
        finally:sys.executable=original_python
        assert not u.probing
        until=time.monotonic()+70
        while time.monotonic()<until and u.data['status']=='checking':app.processEvents();time.sleep(.02)
        assert u.data['status']=='available',u.data
        assert panel.update_apply.isEnabled()
        print('CP949 default-text simulation/UTF8=0: settings, Korean path and manual update during automatic probe passed: '+u.data['version'],flush=True)
    finally:p.shutdown();app.processEvents()
