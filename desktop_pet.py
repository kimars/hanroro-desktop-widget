"""A small, non-activating desktop companion. No full-screen repaint or disk I/O per frame."""
from __future__ import annotations
import ctypes
import random
import sys
import time
from dataclasses import dataclass
from ctypes import wintypes
from PySide6.QtCore import QPoint, QRect, Qt, QTimer
from PySide6.QtGui import QBitmap, QCursor, QImage, QPainter, QPixmap, QRegion
from PySide6.QtWidgets import QApplication, QMenu, QWidget
from desktop_events import WINDOWPOS


@dataclass
class PetMotion:
    x: float = 80
    y: float = 0
    direction: int = 1
    mode: str = 'idle'
    age: float = 0
    until: float = 2
    velocity: float = 0
    def step(self, dt, bounds, size, speed, walking=True, rng=random):
        """Logical screen coordinates, bounded time step after suspend/slow frames."""
        dt=max(0,min(.1,dt));self.age+=dt
        left,top,right,bottom=bounds;floor=max(top,bottom-size)
        if self.mode=='held':return
        if self.mode=='fall':
            self.velocity=min(1000,self.velocity+1200*dt);self.y+=self.velocity*dt
            if self.y>=floor:self.y=floor;self.mode='sit';self.age=0;self.until=1.5;self.velocity=0
        elif self.mode=='walk' and walking:
            self.y=floor;self.x+=self.direction*speed*dt
            if self.x<=left:self.direction=1
            elif self.x>=right-size:self.direction=-1
        else:self.y=floor
        self.x=max(left,min(max(left,right-size),self.x));self.y=max(top,min(floor,self.y))
        if self.mode!='fall' and self.age>=self.until:
            self.mode='walk' if walking and self.mode!='walk' else rng.choice(('idle','sit'))
            self.age=0;self.until=rng.uniform(4,10) if self.mode=='walk' else rng.uniform(2,5)
        if not walking and self.mode=='walk':self.mode='idle';self.age=0;self.until=3
    @property
    def frame(self):
        if self.mode=='walk':return (0,1,2,1)[int(self.age*8)%4]
        return 4 if self.mode in ('held','fall') else 5 if self.mode=='sit' else 3


class PetWindow(QWidget):
    def __init__(self, controller):
        super().__init__(None,Qt.WindowType.Tool|Qt.WindowType.FramelessWindowHint|Qt.WindowType.WindowDoesNotAcceptFocus)
        self.c=controller;self._allow_zorder=False;self._press=None;self._dragging=False
        self.setAttribute(Qt.WidgetAttribute.WA_TranslucentBackground)
        self.setAttribute(Qt.WidgetAttribute.WA_ShowWithoutActivating)
        self.setFocusPolicy(Qt.FocusPolicy.NoFocus);self.setWindowTitle('한로로');self.setCursor(Qt.CursorShape.OpenHandCursor)
        self.images=[];self.frames=[];self._frame_key=None;self._draw=None
    def load(self, path, size):
        image=QImage(str(path))
        if image.isNull():raise ValueError('한로로 사진을 불러올 수 없습니다.')
        self.images=[image]
        self.setFixedSize(size,size);self.frames=[]
        # The original photographs are kept intact: only whole-cutout transforms animate.
        for i in range(6):
            im=self.images[0]
            scaled=QPixmap.fromImage(im).scaled(round(size*.88),round(size*.9),Qt.AspectRatioMode.KeepAspectRatio,Qt.TransformationMode.SmoothTransformation)
            frame=QPixmap(size,size);frame.fill(Qt.GlobalColor.transparent);painter=QPainter(frame);painter.setRenderHint(QPainter.RenderHint.SmoothPixmapTransform)
            angle=(-1.5,0,1.5,0,-5,1.5)[i]
            bob=(2,0,2,0,6,0)[i]
            painter.translate(size/2,size-4-bob);painter.rotate(angle);painter.drawPixmap(round(-scaled.width()/2),-scaled.height(),scaled);painter.end();self.frames.append(frame)
        self.poses={}
        for i,pixmap in enumerate(self.frames):
            for direction in (1,-1):
                pix=pixmap if direction==1 else QPixmap.fromImage(pixmap.toImage().flipped(Qt.Orientation.Horizontal))
                mask=QRegion(QBitmap.fromImage(pix.toImage().createAlphaMask(Qt.ImageConversionFlag.ThresholdAlphaDither)))
                self.poses[(i,direction)]=(pix,mask)
        self._frame_key=None;self.pose()
    def pose(self):
        m=self.c.motion;key=(m.frame,m.direction)
        if key==self._frame_key:return
        self._frame_key=key;self._draw,mask=self.poses[key]
        # Cached alpha masks leave transparent corners clickable without per-frame decoding.
        self.setMask(mask);self.update()
    def paintEvent(self,event):
        if self._draw:
            painter=QPainter(self);painter.drawPixmap(0,0,self._draw)
    def mousePressEvent(self,event):
        if event.button()==Qt.MouseButton.LeftButton:
            self._press=event.globalPosition().toPoint();self._offset=event.position().toPoint();self._dragging=False
            self.c.motion.mode='held';self.c.motion.age=0;self.c.motion.velocity=0;self.pose();self.setCursor(Qt.CursorShape.ClosedHandCursor);self.c.wake()
            event.accept()
    def mouseMoveEvent(self,event):
        if self._press is None:return
        point=event.globalPosition().toPoint()
        if (point-self._press).manhattanLength()>QApplication.startDragDistance():self._dragging=True
        if self._dragging:
            screen=QApplication.screenAt(point)
            if screen:self.c.screen=screen
            p=point-self._offset;g=self.c.screen.availableGeometry();s=self.width()
            self.c.motion.x=max(g.left(),min(g.right()+1-s,p.x()));self.c.motion.y=max(g.top(),min(g.bottom()+1-s,p.y()));self.move(round(self.c.motion.x),round(self.c.motion.y))
    def mouseReleaseEvent(self,event):
        if event.button()!=Qt.MouseButton.LeftButton or self._press is None:return
        self._press=None;self.setCursor(Qt.CursorShape.OpenHandCursor)
        self.c.motion.mode='fall' if self._dragging else 'idle';self.c.motion.age=0;self.c.motion.until=2
        self.c.motion.velocity=0;self.c.wake();self.c.remember()
    def contextMenuEvent(self,event):
        menu=QMenu(self);pause=menu.addAction('움직임 멈추기' if self.c.b.store.data.get('petWalking',True) else '다시 움직이기')
        settings=menu.addAction('캐릭터 설정');hide=menu.addAction('캐릭터 숨기기')
        chosen=menu.exec(event.globalPos())
        if chosen==pause:self.c.b.set_option('petWalking',not self.c.b.store.data.get('petWalking',True))
        elif chosen==settings:self.c.b.requestSection.emit(8)
        elif chosen==hide:self.c.b.set_option('petEnabled',False)
    def nativeEvent(self,event_type,message):
        if sys.platform=='win32' and bytes(event_type) in (b'windows_generic_MSG',b'windows_dispatcher_MSG'):
            msg=ctypes.cast(int(message),ctypes.POINTER(wintypes.MSG)).contents
            if msg.message==0x0021:return True,3 # MA_NOACTIVATE: grabbing must not steal typing focus.
            if msg.message==0x0046 and msg.lParam and not self._allow_zorder:
                ctypes.cast(msg.lParam,ctypes.POINTER(WINDOWPOS)).contents.flags|=0x0004
        return super().nativeEvent(event_type,message)


class DesktopPet:
    def __init__(self,program):
        self.p=program;self.b=program.bridge;self.b.pet_controller=self;self.motion=PetMotion();self.window=None;self.screen=None;self.active=False;self._size=0;self._appearance=None;self._closed=False
        self.timer=QTimer(program.app);self.timer.timeout.connect(self.advance);self.last=time.monotonic()
        self.b.stateChanged.connect(self.configure)
    def bounds(self):
        g=self.screen.availableGeometry();return g.left(),g.top(),g.right()+1,g.bottom()+1
    def configure(self):
        if self._closed:return
        enabled=self.b.desktop and self.b.store.data.get('petEnabled',True)
        if not enabled:self.hide();return
        if self.screen not in self.p.app.screens():self.screen=self.p.screen
        size=int(self.b.store.data.get('petSize',240))
        if self.window is None:self.window=PetWindow(self)
        appearance=self.b.store.data.get('petPhoto','coat')
        if self._size!=size or self._appearance!=appearance:
            self._size=size;self._appearance=appearance;self.window.load(self.b.assets/'pet'/('seated.png' if appearance=='tee' else 'standing.png'),size)
        if not self.active:
            g=self.screen.availableGeometry();self.motion.x=g.left()+g.width()*.7;self.motion.y=g.bottom()+1-size
            saved=self.b.store.data.get('petPosition',{})
            if saved.get('screen')==self.screen.name():
                self.motion.x=g.left()+max(0,min(1,saved.get('x',.7)))*max(0,g.width()-size)
            self.active=True;self.window.move(round(self.motion.x),round(self.motion.y));self.window.show()
            self.attach()
        self.motion.step(0,self.bounds(),size,0,self.b.store.data.get('petWalking',True));self.window.pose();self.wake()
    def attach(self):
        if sys.platform!='win32':return
        host=self.p.host;hwnd=int(self.window.winId())
        host.setlong(hwnd,-20,(host.getlong(hwnd,-20)|0x80|0x08000000)&~0x40008)
        host.setlong(hwnd,-8,int(host.progman or 0));self.sync_stack()
    def sync_stack(self):
        if not self.active or self.window is None or sys.platform!='win32':return
        host=self.p.host;hwnd=int(self.window.winId())
        if not host.overlay or not host.u.IsWindow(host.overlay):return
        previous=host.u.GetWindow(host.overlay,3)
        if not previous or previous==hwnd:return
        self.window._allow_zorder=True
        try:host.u.SetWindowPos(hwnd,previous,0,0,0,0,0x0001|0x0002|0x0010|0x0200)
        finally:self.window._allow_zorder=False
    def wake(self):
        if not self.active:return
        self.last=time.monotonic();self.timer.start(33)
    def advance(self):
        if not self.active:return
        now=time.monotonic();dt=now-self.last;self.last=now
        if self.screen not in self.p.app.screens():self.screen=self.p.screen
        moving=self.b.store.data.get('petWalking',True) and self.b.store.data.get('motion',True)
        self.motion.step(dt,self.bounds(),self._size,float(self.b.store.data.get('petSpeed',55)),moving)
        self.window.move(round(self.motion.x),round(self.motion.y));self.window.pose()
        interval=33 if self.motion.mode in ('walk','fall','held') else 100
        if self.timer.interval()!=interval:self.timer.setInterval(interval)
    def pause(self,paused):
        if not self.active:return
        if paused:self.timer.stop();self.window.hide()
        elif not self.window.isVisible():self.window.show();self.sync_stack();self.wake()
    def remember(self):
        g=self.screen.availableGeometry();self.b.store.data['petPosition']={'screen':self.screen.name(),'x':max(0,min(1,(self.motion.x-g.left())/max(1,g.width()-self._size)))}
        self.b.changed()
    def reset(self):
        if not self.b.store.data.get('petEnabled',True):self.b.set_option('petEnabled',True)
        if not self.active:return
        self.screen=self.p.screen;g=self.screen.availableGeometry();self.motion=PetMotion(g.center().x()-self._size/2,g.bottom()+1-self._size)
        self.window.move(round(self.motion.x),round(self.motion.y));self.window.pose();self.wake()
    def hide(self):
        self.active=False;self.timer.stop()
        if self.window:self.window.hide();self.window._press=None
    def close(self):
        self._closed=True;self.hide()
        if self.window:self.window.close();self.window.deleteLater();self.window=None
