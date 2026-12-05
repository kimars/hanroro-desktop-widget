"""Short-lived, input-transparent desktop child; native wallpaper remains the fallback."""
from pathlib import Path
from PySide6.QtCore import QObject,QTimer,Qt,QUrl,QMetaObject
from PySide6.QtGui import QColor
from PySide6.QtQuick import QQuickView
class PhotoTransition(QObject):
    def __init__(self,program):
        super().__init__(program.app);self.program=program;self.view=None;self.request=None;self.callback=None;self.finished=False;self.applied=False;self.waiting_frame=False
        self.deadline=QTimer(self);self.deadline.setSingleShot(True);self.deadline.setInterval(2500);self.deadline.timeout.connect(self.fallback)
    def start(self,previous,request,callback):
        self.close();d=self.program.store.data
        if not (d.get('photoTransition',True) and d['motion'] and d['backgroundMode']=='image' and previous and Path(previous).is_file() and previous!=request['path']):return False
        self.request=request;self.callback=callback;self.finished=False;self.applied=False;self.waiting_frame=False
        view=QQuickView();self.view=view;view.setTitle('한로로 배경 전환');view.setFlags(Qt.Tool|Qt.FramelessWindowHint|Qt.WindowDoesNotAcceptFocus|Qt.WindowTransparentForInput);view.setColor(QColor('transparent'));view.setResizeMode(QQuickView.SizeRootObjectToView);view.setScreen(self.program.screen);view.setGeometry(self.program.screen.geometry())
        duration=d['photoTransitionMs'];entries=self.program.bridge.wallpaper_entries()
        if d['wallpaperRotation'] and entries:duration=min(duration,max(150,round(min(r['seconds'] for r in entries)*800)))
        view.setInitialProperties({'previousSource':QUrl.fromLocalFile(previous),'nextSource':QUrl.fromLocalFile(request['path']),'duration':duration});view.setSource(QUrl.fromLocalFile(str(Path(__file__).resolve().parent/'qml/PhotoTransition.qml')))
        root=view.rootObject()
        if not root:QTimer.singleShot(0,self.fallback);return True
        root.readyChanged.connect(self.ready);root.completed.connect(lambda:self.completed() if self.request is request else None);self.deadline.start()
        if root.property('ready'):QTimer.singleShot(0,self.ready)
        return True
    def ready(self):
        if not self.view or not self.request or not self.deadline.isActive() or self.waiting_frame:return
        root=self.view.rootObject()
        if not root or not root.property('ready'):return
        self.deadline.stop()
        try:attached=self.program.host.attach_photo_transition(int(self.view.winId()),self.program.screen)
        except Exception:attached=False
        if not attached:self.fallback();return
        self.waiting_frame=True;request=self.request;view=self.view
        def presented():
            if self.request is not request or not self.waiting_frame:return
            self.waiting_frame=False;self.deadline.stop()
            try:view.frameSwapped.disconnect(presented)
            except (RuntimeError,TypeError):pass
            QMetaObject.invokeMethod(root,'start')
            if self.callback:self.callback(request)
        view.frameSwapped.connect(presented,Qt.QueuedConnection);self.deadline.start(1500);view.show();view.requestUpdate()
    def fallback(self):
        request,callback=self.request,self.callback;self.close()
        if request and callback:callback(request)
    def native_finished(self,request,ok):
        if not self.request or self.request['signature']!=request['signature']:return
        self.applied=ok
        if not ok or self.finished:self.close()
    def completed(self):
        self.finished=True
        if self.applied:self.close()
    def close(self):
        self.deadline.stop();view=self.view;self.view=None;self.request=None;self.callback=None
        if view:view.hide();view.close();view.deleteLater()
