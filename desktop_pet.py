"""A small, non-activating desktop companion. No full-screen repaint or disk I/O per frame."""
from __future__ import annotations
import ctypes
import math
import random
import sys
import time
from dataclasses import dataclass
from ctypes import wintypes
from PySide6.QtCore import QPoint, QRect, QRectF, QPointF, Qt, QTimer
from PySide6.QtGui import QBitmap, QColor, QCursor, QImage, QPainter, QPainterPath, QPixmap, QRegion, QImageReader
from PySide6.QtWidgets import QApplication, QMenu, QWidget
from desktop_events import WINDOWPOS


BUBBLE_HEIGHT=100
CHAT={
    "idle":("안녕!", "오늘도 좋은 하루 보내.", "음악 들을까?", "잠깐 쉬어 갈까?"),
    "held":("앗, 어디로 가?", "살살 옮겨 줘!"),
    "drop":("여기 좋다.", "도착!"),
}

def follow(current,target,dt,rate=24):
    return current+(target-current)*(-math.expm1(-rate*max(0,min(.1,dt))))

@dataclass
class PetMotion:
    x: float = 80
    y: float = 0
    direction: int = 1
    mode: str = 'idle'
    age: float = 0
    until: float = 2
    velocity: float = 0
    horizontal: float = 0
    landing: float = 0
    def step(self, dt, bounds, size, speed, walking=True, rng=random):
        """Logical screen coordinates, bounded time step after suspend/slow frames."""
        dt=max(0,min(.05,dt));self.age+=dt;self.landing=max(0,self.landing-dt)
        left,top,right,bottom=bounds;floor=max(top,bottom-size)
        if self.mode=='held':self.horizontal=0;return
        if not walking and self.mode=='walk':self.mode='idle';self.age=0;self.until=3
        target=self.direction*speed if self.mode=='walk' and walking else 0
        self.horizontal=follow(self.horizontal,target,dt,10)
        if abs(self.horizontal)<.05:self.horizontal=0
        self.x+=self.horizontal*dt
        if self.mode=='fall':
            self.velocity=min(1000,self.velocity+1200*dt);self.y+=self.velocity*dt
            if self.y>=floor:self.y=floor;self.mode='sit';self.age=0;self.until=1.5;self.velocity=0;self.landing=.4
        elif self.mode=='walk' and walking:
            self.y=floor
            if self.x<=left:self.direction=1;self.horizontal=abs(self.horizontal)*.3
            elif self.x>=right-size:self.direction=-1;self.horizontal=-abs(self.horizontal)*.3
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
        self.images=[];self.speech='';self.speech_until=0;self.visual_angle=0;self.drag_tilt=0;self.phase=0;self.walk_blend=0;self._mask_key=None;self._fade_start=0;self._previous=None
    def load(self, path, size):
        reader=QImageReader(str(path));dimensions=reader.size()
        image=reader.read() if 0<dimensions.width()*dimensions.height()<=24000000 else QImage()
        if image.isNull():image=QImage(str(self.c.b.assets/'pet/standing.png'))
        if image.isNull():raise ValueError('한로로 사진을 불러올 수 없습니다.')
        self.images=[image]
        self._previous_mask=getattr(self,'body_mask',None);self._previous=getattr(self,'base',None);self._fade_start=time.monotonic()
        self.base=QPixmap.fromImage(image).scaled(round(size*.88),round(size*.9),Qt.AspectRatioMode.KeepAspectRatio,Qt.TransformationMode.SmoothTransformation)
        self.setFixedSize(size,size+BUBBLE_HEIGHT)
        self.body_mask=QRegion()
        for i in range(5):
            pix=QPixmap(size,size);pix.fill(Qt.GlobalColor.transparent);paint=QPainter(pix);paint.translate(size/2,size-8);paint.rotate(-8+i*4);paint.drawPixmap(round(-self.base.width()/2),-self.base.height(),self.base);paint.end()
            self.body_mask=self.body_mask.united(QRegion(QBitmap.fromImage(pix.toImage().createAlphaMask(Qt.ImageConversionFlag.ThresholdAlphaDither))))
        self._mask_key=None;self.pose()
    def pose(self):
        key=(self.c.motion.direction,bool(self.speech),self._previous is not None)
        if self._mask_key!=key:
            self._mask_key=key;mask=self.body_mask
            if self._previous is not None and self._previous_mask is not None:mask=mask.united(self._previous_mask)
            if key[0]<0:
                from PySide6.QtGui import QTransform
                mask=QTransform(-1,0,0,1,self.width(),0).map(mask)
            mask=mask.translated(0,BUBBLE_HEIGHT)
            if self.speech:mask=mask.united(QRegion(QRect(8,6,self.width()-16,88)))
            self.setMask(mask);self.update()
    def say(self,text,duration=4.5):
        self.speech=str(text).strip()[:160];self.speech_started=time.monotonic();self.speech_until=self.speech_started+duration;self.pose()
    def animate(self,dt):
        if self._previous is not None and time.monotonic()-self._fade_start>=.3:self._previous=None;self._previous_mask=None
        self.phase+=max(0,min(.1,dt));m=self.c.motion
        self.walk_blend=follow(self.walk_blend,1 if m.mode=='walk' else 0,dt,10)
        target=self.drag_tilt if m.mode=='held' else 0
        self.visual_angle=follow(self.visual_angle,target,dt,12)
        self.drag_tilt=follow(self.drag_tilt,0,dt,8)
        if self.speech and time.monotonic()>=self.speech_until:self.speech='';self.pose()
        if m.mode in ('walk','held','fall') or self.walk_blend>.01 or m.landing>0 or self.speech or self._previous is not None:self.update()
    def paintEvent(self,event):
        if not getattr(self,'base',None):return
        painter=QPainter(self);painter.setRenderHint(QPainter.RenderHint.Antialiasing);painter.setRenderHint(QPainter.RenderHint.SmoothPixmapTransform)
        m=self.c.motion;moving=self.c.b.store.data.get('motion',True)
        sway=math.sin(self.phase*9)*1.1*self.walk_blend if moving else 0
        bob=(1-math.cos(self.phase*18))*.5*self.walk_blend if moving else 0
        landing=math.sin((.4-m.landing)*math.pi/.4)*2 if m.landing>0 and moving else 0
        painter.save();painter.translate(self.width()/2+(m.x-round(m.x)),BUBBLE_HEIGHT+self.c._size-8-bob+landing+(m.y-round(m.y)));painter.scale(m.direction,1);painter.rotate(self.visual_angle+sway)
        progress=min(1,(time.monotonic()-self._fade_start)/.3)
        if self._previous is not None and progress<1:
            painter.setOpacity(1-progress);painter.drawPixmap(round(-self._previous.width()/2),-self._previous.height(),self._previous)
            painter.setOpacity(progress)
        painter.drawPixmap(round(-self.base.width()/2),-self.base.height(),self.base);painter.restore()
        if self.speech:
            if moving:painter.setOpacity(max(0,min(1,(time.monotonic()-self.speech_started)/.18,(self.speech_until-time.monotonic())/.25)))
            dark=self.c.b.store.data.get('theme')=='night'
            painter.setPen(QColor('#53635b' if dark else '#deded5'));painter.setBrush(QColor('#26392f' if dark else '#fffdf5'))
            box=QRectF(8,6,self.width()-16,76);painter.drawRoundedRect(box,16,16)
            tail=QPainterPath(QPointF(self.width()/2-7,81));tail.lineTo(self.width()/2,91);tail.lineTo(self.width()/2+7,81);painter.fillPath(tail,QColor('#26392f' if dark else '#fffdf5'))
            font=QApplication.font();font.setPointSizeF(10);painter.setFont(font);painter.setPen(QColor('#f7f4e9' if dark else '#293b33'));painter.drawText(box.adjusted(12,8,-12,-8),Qt.AlignmentFlag.AlignCenter|Qt.TextFlag.TextWordWrap,self.speech)
    def mousePressEvent(self,event):
        if event.button()==Qt.MouseButton.LeftButton:
            if self.speech and event.position().y()<BUBBLE_HEIGHT:self.speech='';self.pose();return
            self.c.speak('held')
            self._press=event.globalPosition().toPoint();self._offset=event.position().toPoint()-QPoint(0,BUBBLE_HEIGHT);self._dragging=False
            self.c.motion.mode='held';self.c.motion.age=0;self.c.motion.velocity=0;self.pose();self.setCursor(Qt.CursorShape.ClosedHandCursor);self.c.wake()
            event.accept()
    def mouseMoveEvent(self,event):
        if self._press is None:return
        point=event.globalPosition().toPoint()
        if (point-self._press).manhattanLength()>QApplication.startDragDistance():self._dragging=True
        if self._dragging:
            screen=QApplication.screenAt(point)
            if screen:self.c.screen=screen
            p=point-self._offset;g=self.c.screen.availableGeometry()
            old=self.c.motion.x;self.c.motion.x=max(g.left(),min(g.right()+1-self.c._size,p.x()));self.c.motion.y=max(g.top()+BUBBLE_HEIGHT,min(g.bottom()+1-self.c._size,p.y()));self.drag_tilt=max(-7,min(7,(old-self.c.motion.x)*.16));self.c.present()
    def mouseReleaseEvent(self,event):
        if event.button()!=Qt.MouseButton.LeftButton or self._press is None:return
        self._press=None;self.setCursor(Qt.CursorShape.OpenHandCursor)
        self.c.motion.mode='fall' if self._dragging else 'idle';self.c.motion.age=0;self.c.motion.until=2
        self.c.motion.velocity=0;self.c.motion.horizontal=0;self.c.wake();self.c.speak('drop' if self._dragging else 'idle',force=True);self.c.remember()
    def contextMenuEvent(self,event):
        menu=QMenu(self);pause=menu.addAction('움직임 멈추기' if self.c.b.store.data.get('petWalking',True) else '다시 움직이기')
        chat=menu.addAction('말 걸기');change=menu.addAction('다른 모습')
        settings=menu.addAction('캐릭터 설정');hide=menu.addAction('캐릭터 숨기기')
        chosen=menu.exec(event.globalPos())
        if chosen==pause:self.c.b.set_option('petWalking',not self.c.b.store.data.get('petWalking',True))
        elif chosen==chat:self.c.speak('idle',force=True)
        elif chosen==change:self.c.next_look()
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
        self.p=program;self.b=program.bridge;self.b.pet_controller=self;self.motion=PetMotion();self.window=None;self.screen=None;self.active=False;self._size=0;self._appearance=None;self._closed=False;self._last_chat=0;self._next_chat=time.monotonic()+15;self._next_look=time.monotonic()+90;self._auto_look=0;self._config_signature=None;self._suspended=False
        self.timer=QTimer(program.app);self.timer.setTimerType(Qt.TimerType.PreciseTimer);self.timer.timeout.connect(self.advance);self.last=time.monotonic()
        self.b.stateChanged.connect(self.configure)
    def bounds(self):
        g=self.screen.availableGeometry();return g.left(),g.top()+BUBBLE_HEIGHT,g.right()+1,g.bottom()+1
    def configure(self):
        if self._closed:return
        enabled=self.b.desktop and self.b.store.data.get('petEnabled',True)
        if not enabled:self.hide();return
        if self.screen not in self.p.app.screens():self.screen=self.p.screen
        size=int(self.b.store.data.get('petSize',240))
        if self.window is None:self.window=PetWindow(self)
        appearance=self.b.store.data.get('petPhoto','coat')
        paths=self.looks();signature=(size,appearance,tuple(str(p) for p in paths))
        if self._config_signature!=signature:
            self._config_signature=signature;self._size=size;self._appearance=appearance
            if appearance=='auto':path=paths[self._auto_look%len(paths)]
            elif appearance.startswith('custom:'):
                index=int(appearance.split(':')[1])+2;path=paths[index] if index<len(paths) else paths[0]
            else:path=paths[1 if appearance=='tee' else 0]
            if appearance!='auto':self._auto_look=paths.index(path)
            self.window.load(path,size)
        if not self.active:
            g=self.screen.availableGeometry();self.motion.x=g.left()+g.width()*.7;self.motion.y=g.bottom()+1-size
            saved=self.b.store.data.get('petPosition',{})
            if saved.get('screen')==self.screen.name():
                self.motion.x=g.left()+max(0,min(1,saved.get('x',.7)))*max(0,g.width()-size)
            self.active=True;self.present();self.window.show()
            self.attach()
        if not self.b.store.data.get('petChat',True):self.window.speech=''
        self.motion.step(0,self.bounds(),size,0,self.b.store.data.get('petWalking',True));self.window.pose()
        if not self._suspended:self.wake()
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
        self.last=time.monotonic();self.timer.start(16)
    def advance(self):
        if not self.active:return
        now=time.monotonic();dt=now-self.last;self.last=now
        if self.screen not in self.p.app.screens():self.screen=self.p.screen
        moving=self.b.store.data.get('petWalking',True) and self.b.store.data.get('motion',True)
        self.motion.step(dt,self.bounds(),self._size,float(self.b.store.data.get('petSpeed',55)),moving)
        self.present();self.window.animate(dt);self.window.pose()
        now=time.monotonic()
        if now>=self._next_chat:self.speak('idle');self._next_chat=now+self.b.store.data.get('petChatInterval',90)
        if self._appearance=='auto' and now>=self._next_look and self.motion.mode not in ('held','fall'):self.next_look();self._next_look=now+90
        interval=16 if self.motion.mode in ('walk','fall','held') or self.window.walk_blend>.01 or self.motion.landing>0 or self.window.speech or self.window._previous is not None else 100
        if self.timer.interval()!=interval:self.timer.setInterval(interval)
    def pause(self,paused):
        self._suspended=paused
        if not self.active:return
        if paused:self.timer.stop();self.window.hide()
        elif not self.window.isVisible():self.window.show();self.sync_stack();self.wake()
    def present(self):
        if self.window:self.window.move(round(self.motion.x),round(self.motion.y)-BUBBLE_HEIGHT)
    def looks(self):
        from pathlib import Path
        return [self.b.assets/'pet/standing.png',self.b.assets/'pet/seated.png']+[Path(p) if Path(p).is_file() else self.b.assets/'pet/standing.png' for p in self.b.store.data.get('petPhotos',[])]
    def next_look(self):
        if not self.active:return
        paths=self.looks();self._auto_look=(self._auto_look+1)%len(paths);self.window.load(paths[self._auto_look],self._size);self.wake()
    def speak(self,kind='idle',force=False):
        if not self.active or self._suspended or not self.b.store.data.get('petChat',True):return
        now=time.monotonic()
        if not force and now-self._last_chat<7:return
        phrases=self.b.store.data.get('petPhrases',[]) if kind=='idle' else []
        phrases=phrases or CHAT.get(kind,CHAT['idle']);text=random.choice(phrases)
        if self.window.speech==text and len(phrases)>1:text=phrases[(phrases.index(text)+1)%len(phrases)]
        self._last_chat=now;self.window.say(text);self.wake()
    def remember(self):
        g=self.screen.availableGeometry();self.b.store.data['petPosition']={'screen':self.screen.name(),'x':max(0,min(1,(self.motion.x-g.left())/max(1,g.width()-self._size)))}
        self.b.changed()
    def reset(self):
        if not self.b.store.data.get('petEnabled',True):self.b.set_option('petEnabled',True)
        if not self.active:return
        self.screen=self.p.screen;g=self.screen.availableGeometry();self.motion=PetMotion(g.center().x()-self._size/2,g.bottom()+1-self._size)
        self.present();self.window.pose();self.wake()
    def hide(self):
        self.active=False;self.timer.stop()
        if self.window:self.window.hide();self.window._press=None;self.window.speech=''
    def close(self):
        self._closed=True;self.hide()
        if self.window:self.window.close();self.window.deleteLater();self.window=None
