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
        w=c.window;assert w.images and not w.base.isNull() and not w.mask().isEmpty()
        assert not w.mask().contains(QPoint(0,0))
        assert w.windowFlags() & Qt.WindowType.WindowDoesNotAcceptFocus
        c.motion.mode='walk';c.motion.until=100
        for _ in range(100):c.advance()
        assert b.writes==0
        # Use a point inside the idle character; events must not open any settings window.
        c.motion.mode='idle';w.pose();point=QPoint(90,190)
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

def test_speech_preferences_expiry_dismissal_and_render(capsys):
    import time
    c,b=make_pet()
    try:
        w=c.window;b.store.data['petPhrases']=['오늘도 반가워'];c.speak(force=True)
        assert w.speech=='오늘도 반가워' and w.mask().contains(QPoint(40,40))
        assert not w.grab().isNull()
        c.motion.direction=-1;w.pose();assert not w.mask().isEmpty() and not w.grab().isNull()
        QTest.mouseClick(w,Qt.MouseButton.LeftButton,pos=QPoint(40,40));assert not w.speech
        assert not w.mask().contains(QPoint(40,40))
        c.speak(force=True);w.speech_until=time.monotonic()-1;w.animate(.016);assert not w.speech
        b.set_option('petChat',False);c.speak(force=True);assert not w.speech
        c.pause(True);c.speak(force=True);assert not w.speech and not c.timer.isActive()
        assert 'Error calling Python override' not in capsys.readouterr().err
    finally:c.close()

def test_continuous_drag_sway_and_automatic_appearance():
    import time
    c,b=make_pet()
    try:
        w=c.window;c.motion.mode='held';w.drag_tilt=7;w.animate(.016);one=w.visual_angle
        w.animate(.016);two=w.visual_angle
        assert 0<one<two<7
        w.phase=0;w.animate(.016);assert w.phase==.016
        c.motion.mode='walk';c.motion.until=100;c.last=time.monotonic()-.016;c.advance();assert c.timer.interval()==16
        b.set_option('petPhoto','auto');before=w.base.size();c.motion.mode='idle';c._next_look=0;c.last=time.monotonic()-.016;c.advance()
        assert c._auto_look==1 and w.base.size()!=before and w._previous is not None
        c.motion.mode='held';c._next_look=0;c.advance();assert c._auto_look==1
    finally:c.close()

def test_smooth_start_brake_and_portable_custom_looks(tmp_path):
    from state import Store
    from PySide6.QtGui import QImage,QColor
    m=PetMotion(x=300,y=800,mode='walk',until=100);speeds=[]
    for _ in range(10):m.step(.016,(0,0,1920,1080),240,55);speeds.append(m.horizontal)
    assert 0<speeds[0]<speeds[-1]<55
    old=m.horizontal;m.step(.016,(0,0,1920,1080),240,55,False);assert 0<m.horizontal<old
    image=QImage(40,100,QImage.Format.Format_ARGB32);image.fill(QColor('red'));path=tmp_path/'look.png';image.save(str(path))
    store=Store(tmp_path/'one');store.data.update(petPhotos=[store.ingest(path)],petPhoto='custom:0',petPhrases=['반가워'])
    archive=tmp_path/'look.hanroom';store.export_scene(archive,'unused');other=Store(tmp_path/'two');other.import_scene(archive)
    assert other.data['petPhoto']=='custom:0' and Path(other.data['petPhotos'][0]).is_file() and other.data['petPhrases']==['반가워']
    assert validate({'petPhoto':'custom:999','petChatInterval':float('inf'),'petPhrases':[1,'   ','안녕']})['petPhrases']==['안녕']
