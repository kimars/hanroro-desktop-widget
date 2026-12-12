"""Exercise real pythonw counters and recovery in the installed embedded runtime."""
import sys,time
from pathlib import Path
core=Path(sys.argv[1]).resolve();sys.path.insert(0,str(core))
from PySide6.QtWidgets import QApplication
from telemetry_link import TelemetryLink
app=QApplication([])
def pump(predicate,timeout=35):
    end=time.monotonic()+timeout
    while time.monotonic()<end:
        app.processEvents();time.sleep(.02)
        if predicate():return
    raise AssertionError('Packaged telemetry failed to recover numeric CPU/RAM')
python=sys.executable
sys.executable=str(core/'pythonw.exe')
link=TelemetryLink(core/'main.py');link.configure(audio=False,monitor=True)
try:
    pump(lambda:link.data['cpu'] is not None and link.data['ramTotal'] is not None)
    old=link.process;assert link.data['ramTotal']>0
    old.kill()
    pump(lambda:link.restart.isActive() or link.process is not old)
    pump(lambda:link.process is not None and link.process is not old and link.data['cpu'] is not None and not link.data['error'])
    assert link.config=={'audio':False,'monitor':True}
    print('Packaged telemetry: real pythonw CPU/RAM readings and automatic recovery after worker termination passed.',flush=True)
finally:link.close();sys.executable=python
assert link.process is None and not link.restart.isActive()
