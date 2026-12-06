import random
from pathlib import Path
from types import SimpleNamespace
from PySide6.QtCore import QObject, Signal, QPoint, Qt
from PySide6.QtWidgets import QApplication
from PySide6.QtTest import QTest
from desktop_pet import PetMotion, DesktopPet
from state import validate

class Bridge(QObject):
    stateChanged=Signal()
    requestSection=Signal(int)
    def __init__(self):
        super().__init__();self.desktop=True;self.assets=Path(__file__).resolve().parents[1]/'assets';self.store=SimpleNamespace(data=validate({}));self.writes=0
    def changed(self):self.writes+=1;self.stateChanged.emit()
    def set_option(self,k,v):self.store.data[k]=v;self.changed()

def make_pet():
    app=QApplication.instance();b=Bridge();p=SimpleNamespace(app=app,bridge=b,screen=app.primaryScreen(),host=SimpleNamespace(overlay=0))
    c=DesktopPet(p);c.configure();return c,b

def test_walk_edges_and_drop_are_bounded_even_after_long_suspend():
    m=PetMotion(x=-1450,y=-400,mode='walk',direction=-1,until=100)
    bounds=(-1500,-200,-300,800);rng=random.Random(1)
    for i in range(3000):
        m.step(30 if i==1 else .033,bounds,180,160,True,rng)
        assert -1500<=m.x<=-480 and -200<=m.y<=620
    m.mode='held';m.x=-600;m.y=0;m.step(1,bounds,180,55);assert m.y==0
    m.mode='fall';m.age=0
    for _ in range(100):m.step(.033,bounds,180,55,True,rng)
    assert m.y==620 and m.mode in ('sit','idle','walk')

def test_no_walk_and_untrusted_persistent_values():
    d=validate({'petSize':float('nan'),'petSpeed':99999,'petWalking':False,'petEnabled':False,'petPosition':{'screen':'screen','x':float('nan')}})
    assert d['petSize']==240 and d['petSpeed']==160 and d['petPosition']=={} and not d['petEnabled']
    m=PetMotion(x=300,mode='walk');m.step(.1,(0,0,1920,1080),180,55,False)
    assert m.mode=='idle' and m.x==300

def test_sprite_masks_drag_drop_disable_and_no_per_frame_disk_write():
    c,b=make_pet()
    try:
        w=c.window;assert w.images and len(w.poses)==12 and not w.mask().isEmpty()
        assert not w.mask().contains(QPoint(0,0))
        assert w.windowFlags() & Qt.WindowType.WindowDoesNotAcceptFocus
        c.motion.mode='walk';c.motion.until=100
        for _ in range(100):c.advance()
        assert b.writes==0
        # Use a point inside the idle character; events must not open any settings window.
        c.motion.mode='idle';w.pose();point=QPoint(90,90)
        QTest.mousePress(w,Qt.MouseButton.LeftButton,pos=point)
        assert c.motion.mode=='held'
        QTest.mouseMove(w,point+QPoint(50,-70));QTest.mouseRelease(w,Qt.MouseButton.LeftButton,pos=point+QPoint(50,-70))
        assert c.motion.mode=='fall' and b.writes==1
        for _ in range(200):c.motion.step(.033,c.bounds(),c._size,55)
        assert c.motion.y<=c.bounds()[3]-c._size
        c.pause(True);assert not w.isVisible() and not c.timer.isActive()
        c.pause(False);assert w.isVisible() and c.timer.isActive()
        b.set_option('petEnabled',False);assert not w.isVisible() and not c.timer.isActive()
        b.set_option('petEnabled',True);assert w.isVisible()
        b.desktop=False;c.configure();assert not w.isVisible()
    finally:c.close()
