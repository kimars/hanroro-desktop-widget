"""Exercise the packaged companion, including Windows non-activation, without wallpaper changes."""
import os,sys
from pathlib import Path
from types import SimpleNamespace
core=Path(sys.argv[1]).resolve();sys.path.insert(0,str(core))
if sys.platform!='win32':os.environ.setdefault('QT_QPA_PLATFORM','offscreen')
from PySide6.QtCore import QObject,Signal,Qt,QPoint,QPointF,QEvent
from PySide6.QtWidgets import QApplication
from PySide6.QtGui import QMouseEvent
from desktop_pet import DesktopPet
from windows_desktop import DesktopHost
from state import validate
app=QApplication([])
class Bridge(QObject):
    stateChanged=Signal();requestSection=Signal(int)
    def changed(self):self.stateChanged.emit()
    def set_option(self,k,v):self.store.data[k]=v;self.changed()
b=Bridge();b.desktop=True;b.assets=core/'assets';b.store=SimpleNamespace(data=validate({}))
p=SimpleNamespace(app=app,bridge=b,screen=app.primaryScreen(),host=DesktopHost());pet=DesktopPet(p)
try:
    pet.configure();w=pet.window
    assert not w.base.isNull() and not w.mask().isEmpty() and not w.mask().contains(QPoint(0,0))
    assert w.windowFlags() & Qt.WindowType.WindowDoesNotAcceptFocus
    if sys.platform=='win32':
        hwnd=int(w.winId());host=p.host
        import ctypes
        result=ctypes.c_size_t()
        host.u.SendMessageTimeoutW(hwnd,0x0021,0,0,2,1000,ctypes.byref(result))
        assert result.value==3
        assert not (host.getlong(hwnd,-20)&0x8),'Companion unexpectedly TOPMOST'
    pet.motion.mode='walk';pet.motion.until=100
    for _ in range(90):pet.motion.step(.033,pet.bounds(),pet._size,55);w.pose()
    def mouse(kind,point,button,buttons):
        event=QMouseEvent(kind,QPointF(point),QPointF(w.mapToGlobal(point)),button,buttons,Qt.KeyboardModifier.NoModifier);QApplication.sendEvent(w,event)
    mouse(QEvent.Type.MouseButtonPress,QPoint(90,190),Qt.MouseButton.LeftButton,Qt.MouseButton.LeftButton);assert pet.motion.mode=='held'
    mouse(QEvent.Type.MouseMove,QPoint(140,130),Qt.MouseButton.NoButton,Qt.MouseButton.LeftButton)
    mouse(QEvent.Type.MouseButtonRelease,QPoint(140,130),Qt.MouseButton.LeftButton,Qt.MouseButton.NoButton);assert pet.motion.mode=='fall'
    for _ in range(120):pet.motion.step(.033,pet.bounds(),pet._size,55)
    assert pet.motion.y==pet.bounds()[3]-pet._size
    b.set_option('petEnabled',False);assert not w.isVisible() and not pet.timer.isActive()
    b.set_option('petEnabled',True);assert w.isVisible()
    pet.pause(True);assert not w.isVisible() and not pet.timer.isActive()
    pet.pause(False);assert w.isVisible()
    b.store.data['petPhrases']=['반가워'];pet.speak(force=True);assert w.speech=='반가워' and w.mask().contains(QPoint(40,40));assert not w.grab().isNull()
    b.set_option('petChat',False);assert not w.speech
    b.set_option('petPhoto','auto');before=w.base.size();pet.next_look();assert w.base.size()!=before
    print('Packaged companion: photo alpha, continuous motion, speech/custom text, appearance changes, drag/drop, fullscreen pause and Windows non-activation passed.',flush=True)
finally:pet.close()
