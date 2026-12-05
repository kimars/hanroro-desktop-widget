"""Real Windows WorkerW parenting and animation lifecycle in the packaged runtime."""
import os,sys,tempfile,time
from pathlib import Path
from types import SimpleNamespace
core=Path(sys.argv[1]).resolve();sys.path.insert(0,str(core))
from font_config import configure_windows_fonts
configure_windows_fonts()
from PySide6.QtWidgets import QApplication
from PySide6.QtCore import QObject
from PySide6.QtGui import QImage,QColor
from photo_transition import PhotoTransition
from windows_desktop import DesktopHost
app=QApplication([])
def pump(predicate):
    until=time.monotonic()+5
    while time.monotonic()<until:
        app.processEvents();time.sleep(.01)
        if predicate():return
    raise AssertionError('Windows photo transition timed out')
with tempfile.TemporaryDirectory() as directory:
    paths=[]
    for name,color in [('a','red'),('b','blue')]:
        path=Path(directory)/(name+'.png');image=QImage(160,90,QImage.Format_RGB32);image.fill(QColor(color));image.save(str(path));paths.append(str(path))
    data={'photoTransition':True,'motion':True,'backgroundMode':'image','photoTransitionMs':600,'wallpaperRotation':False};host=DesktopHost();program=SimpleNamespace(app=app,screen=app.primaryScreen(),host=host,store=SimpleNamespace(data=data),bridge=SimpleNamespace(wallpaper_entries=lambda:[]));transition=PhotoTransition(program);calls=[];request={'path':paths[1],'signature':[paths[1],'fixture']}
    try:
        assert transition.start(paths[0],request,calls.append);pump(lambda:bool(calls))
        if transition.view:
            hwnd=int(transition.view.winId());assert host.u.GetParent(hwnd)==host._photo_parent;assert not host.getlong(hwnd,-20)&8;assert host.getlong(hwnd,-16)&0x40000000
            incoming=transition.view.rootObject().findChild(QObject,'incomingPhoto');pump(lambda:0.05<incoming.property('opacity')<.95);pump(lambda:transition.finished);assert transition.view is not None;transition.native_finished(request,True);assert transition.view is None
            print('Packaged photo transition: real WorkerW child, no topmost flag, animated blend and native handoff passed.',flush=True)
        else:print('Packaged photo transition: WorkerW unavailable; native fallback completed without extra window.',flush=True)
    finally:transition.close();app.processEvents()
