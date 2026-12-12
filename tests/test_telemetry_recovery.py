import json,sys,threading,time
from pathlib import Path
from types import SimpleNamespace
from PySide6.QtTest import QTest
import telemetry_link
from telemetry_worker import Counters


def wait_until(predicate,timeout=5000):
    end=time.monotonic()+timeout/1000
    while time.monotonic()<end:
        QTest.qWait(20)
        if predicate():return
    raise AssertionError('telemetry recovery timed out')


def test_process_exit_reconnects_and_keeps_config(tmp_path,monkeypatch):
    marker=tmp_path/'started'
    entry=tmp_path/'worker.py'
    entry.write_text('import json,sys\nfrom pathlib import Path\np=Path('+repr(str(marker))+')\nif not p.exists():\n p.touch()\n sys.exit(4)\nfor line in sys.stdin:\n r=json.loads(line)\n print(json.dumps({"cpu":42,"ram":21,"device":json.dumps(r,sort_keys=True),"levels":[0]*32}),flush=True)\n')
    link=telemetry_link.TelemetryLink(entry)
    monkeypatch.setattr(telemetry_link.sys,'platform','win32')
    link.configure(audio=True,monitor=True)
    try:
        link.start();wait_until(lambda:link.data['cpu']==42)
        assert json.loads(link.data['device'])=={'action':'configure','audio':True,'monitor':True}
        assert link.data['error']=='' and not link.restart.isActive()
        # A stalled worker must be replaced without reopening settings/the app.
        old=link.process;link.last_message=time.monotonic()-10;link.check()
        assert link.process is None and link.restart.isActive()
        wait_until(lambda:link.data['cpu']==42)
        assert link.process is not old
    finally:link.close()
    assert not link.restart.isActive() and link.process is None


def test_startup_grace_and_retry_backoff(tmp_path,monkeypatch):
    entry=tmp_path/'broken.py';entry.write_text('raise SystemExit(2)')
    link=telemetry_link.TelemetryLink(entry)
    monkeypatch.setattr(telemetry_link.sys,'platform','win32')
    try:
        link.start();wait_until(link.restart.isActive)
        assert link.retry_delay==1000
        wait_until(lambda:link.retry_delay==2000)
    finally:link.close()
    QTest.qWait(550)
    assert link.process is None and not link.restart.isActive()


def test_slow_start_is_allowed_and_closed_link_stays_closed(tmp_path,monkeypatch):
    entry=tmp_path/'sleep.py';entry.write_text('import time\ntime.sleep(60)')
    link=telemetry_link.TelemetryLink(entry)
    monkeypatch.setattr(telemetry_link.sys,'platform','win32')
    try:
        link.start();old=link.process;link.last_message=time.monotonic()-10;link.check()
        assert link.process is old and not link.restart.isActive()
        link.last_message=time.monotonic()-31;link.check()
        assert link.process is None and link.restart.isActive()
    finally:link.close()
    link.start();assert link.process is None


def test_hung_gpu_does_not_block_cpu_ram_or_close(monkeypatch):
    entered=threading.Event();release=threading.Event()
    def hang(_):
        entered.set();release.wait(5)
        return SimpleNamespace(gpu=37)
    fake=SimpleNamespace(nvmlInit=lambda:None,nvmlDeviceGetHandleByIndex=lambda _:1,nvmlDeviceGetUtilizationRates=hang,nvmlDeviceGetMemoryInfo=lambda _:SimpleNamespace(used=2**30,total=8*2**30),nvmlDeviceGetName=lambda _:'Fixture GPU',nvmlShutdown=lambda:None)
    monkeypatch.setitem(sys.modules,'pynvml',fake)
    c=Counters()
    try:
        c.sample();assert entered.wait(1)
        begin=time.monotonic();data=c.sample()
        assert time.monotonic()-begin<.5 and data['ramTotal']>0 and 0<=data['cpu']<=100
        assert data['gpu'] is None
        begin=time.monotonic();c.close();assert time.monotonic()-begin<.7
        release.set();end=time.monotonic()+1
        while not c.gpu_reader.updated and time.monotonic()<end:time.sleep(.01)
        assert c.sample()['gpu']==37
        c.gpu_reader.updated=time.monotonic()-4
        assert c.sample()['gpu'] is None
    finally:release.set();c.close()
