import json,logging,math,sys,time
from pathlib import Path
from PySide6.QtCore import QObject,Signal,QProcess,QTimer

EMPTY={'cpu':None,'ram':None,'ramUsed':None,'ramTotal':None,'gpu':None,'gpuUsed':None,'gpuTotal':None,'gpuName':'','levels':[0.]*32,'audioStatus':'','device':'','error':''}
class TelemetryLink(QObject):
    changed=Signal();levelsChanged=Signal()
    def __init__(self,entry,parent=None):
        super().__init__(parent);self.entry=str(entry);self.data=dict(EMPTY);self.process=None;self.buffer=b'';self.config={'audio':False,'monitor':False};self.closed=False;self.last_message=0
        self.watch=QTimer(self);self.watch.setInterval(2000);self.watch.timeout.connect(self.check)
        self.retry_delay=500;self.received=False;self.restart=QTimer(self);self.restart.setSingleShot(True);self.restart.timeout.connect(self.start)
        if sys.platform=='win32':QTimer.singleShot(0,self.start)
        else:self.data['error']='Windows에서 지원합니다.'
    def start(self):
        if self.closed or sys.platform!='win32':return
        self.restart.stop();self.stop_worker();self.buffer=b'';p=QProcess();self.process=p;self.last_message=time.monotonic();self.received=False
        p.readyReadStandardOutput.connect(lambda:self.read() if self.process is p else None)
        p.readyReadStandardError.connect(lambda:logging.warning('Telemetry worker stderr: %s',bytes(p.readAllStandardError()).decode('utf-8','replace')[-1000:]))
        p.started.connect(self.configure)
        p.finished.connect(lambda *_:self.failed(p));p.errorOccurred.connect(lambda *_:self.failed(p) if p.error()==QProcess.ProcessError.FailedToStart else None)
        p.start(sys.executable,['--telemetry-worker'] if getattr(sys,'frozen',False) else [self.entry,'--telemetry-worker']);self.watch.start()
    def configure(self,audio=None,monitor=None):
        previous=dict(self.config)
        if audio is not None:self.config['audio']=bool(audio)
        if monitor is not None:self.config['monitor']=bool(monitor)
        if previous==self.config and (audio is not None or monitor is not None):return
        if self.process and self.process.state()==QProcess.ProcessState.Running:self.process.write((json.dumps({'action':'configure',**self.config})+'\n').encode())
    def read(self):
        if not self.process:return
        self.buffer+=bytes(self.process.readAllStandardOutput())
        if len(self.buffer)>1024*1024:self.recover('시스템 정보에 다시 연결하고 있습니다.');return
        while b'\n' in self.buffer:
            line,self.buffer=self.buffer.split(b'\n',1)
            try:message=json.loads(line)
            except (ValueError,UnicodeError):continue
            if not isinstance(message,dict):continue
            if message.get('error'):
                logging.warning('Telemetry worker error: %s',str(message.get('detail',message['error']))[:1000])
                self.recover('시스템 정보에 다시 연결하고 있습니다.');return
            data={**EMPTY,**{k:v for k,v in message.items() if k in EMPTY}}
            # Bound and sanitize data before it reaches QML animations.
            try:
                levels=[float(v) for v in data.get('levels',[])[:32]]
                data['levels']=[max(0.,min(1.,v)) if math.isfinite(v) else 0. for v in levels]
                data['levels']+=[0.]*(32-len(data['levels']))
            except (ValueError,TypeError,OverflowError):continue
            self.last_message=time.monotonic();self.received=True;self.retry_delay=500
            self.apply(data)
    def apply(self,data):
        old=self.data;self.data=data
        if data['levels']!=old['levels']:self.levelsChanged.emit()
        if {k:v for k,v in data.items() if k!='levels'}!={k:v for k,v in old.items() if k!='levels'}:self.changed.emit()
    def failed(self,p):
        if self.process is p:
            logging.warning('Telemetry worker exited: code=%s status=%s error=%s',p.exitCode(),p.exitStatus(),p.errorString())
            self.recover('정보 연결이 끊겨 다시 연결하고 있습니다.')
    def recover(self,error):
        self.stop_worker();self.apply({**EMPTY,'error':error})
        if not self.closed and not self.restart.isActive():
            logging.warning('Telemetry worker reconnect in %s ms: %s',self.retry_delay,error)
            self.restart.start(self.retry_delay);self.retry_delay=min(15000,self.retry_delay*2)
    def check(self):
        if self.process and time.monotonic()-self.last_message>(7 if self.received else 30):self.recover('시스템 정보에 다시 연결하고 있습니다.')
    def stop_worker(self):
        self.watch.stop();p=self.process;self.process=None
        if p:p.kill();p.waitForFinished(300);p.deleteLater()
    def close(self):self.closed=True;self.restart.stop();self.stop_worker()
