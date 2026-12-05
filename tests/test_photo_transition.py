import time
from pathlib import Path
from types import SimpleNamespace
from PySide6.QtCore import QUrl
from PySide6.QtGui import QImage,QColor
from PySide6.QtQuick import QQuickView
from PySide6.QtTest import QTest
from photo_transition import PhotoTransition

def pump(predicate,timeout=3000):
    until=time.monotonic()+timeout/1000
    while time.monotonic()<until:
        QTest.qWait(10);time.sleep(.002)
        if predicate():return
    raise AssertionError('Transition timed out')

def photos(tmp_path):
    paths=[]
    for name,color in [('red','red'),('blue','blue')]:
        path=tmp_path/(name+'.png');image=QImage(160,90,QImage.Format_RGB32);image.fill(QColor(color));image.save(str(path));paths.append(str(path))
    return paths

def test_images_crossfade_and_hold_until_native_wallpaper_finishes(tmp_path,qt_application):
    previous,nextpath=photos(tmp_path);view=QQuickView();view.setResizeMode(QQuickView.SizeRootObjectToView);view.resize(320,180);view.setInitialProperties({'previousSource':QUrl.fromLocalFile(previous),'nextSource':QUrl.fromLocalFile(nextpath),'duration':500});view.setSource(QUrl.fromLocalFile(str(Path(__file__).resolve().parents[1]/'qml/PhotoTransition.qml')));view.show();root=view.rootObject()
    try:
        pump(lambda:root.property('ready'));from PySide6.QtCore import QMetaObject,QObject
        QMetaObject.invokeMethod(root,'start');incoming=root.findChild(QObject,'incomingPhoto');pump(lambda:0.15<incoming.property('opacity')<.85)
        color=view.grabWindow().pixelColor(160,90);assert color.red()>20 and color.blue()>20
        pump(lambda:incoming.property('opacity')>.99)
    finally:view.close();view.deleteLater()

def test_native_failure_to_attach_falls_back_once_without_extra_window(tmp_path,qt_application):
    previous,nextpath=photos(tmp_path);data={'photoTransition':True,'motion':True,'backgroundMode':'image','photoTransitionMs':200,'wallpaperRotation':False};p=SimpleNamespace(app=qt_application,store=SimpleNamespace(data=data),bridge=SimpleNamespace(wallpaper_entries=lambda:[]),screen=qt_application.primaryScreen(),host=SimpleNamespace(attach_photo_transition=lambda *_:False));transition=PhotoTransition(p);calls=[];request={'path':nextpath,'signature':[nextpath,'screen']}
    try:
        assert transition.start(previous,request,calls.append);pump(lambda:len(calls)==1);assert transition.view is None
        data['motion']=False;assert not transition.start(previous,request,calls.append);assert len(calls)==1
    finally:transition.close()

def test_transition_waits_for_both_animation_and_native_completion(tmp_path,qt_application):
    previous,nextpath=photos(tmp_path);data={'photoTransition':True,'motion':True,'backgroundMode':'image','photoTransitionMs':180,'wallpaperRotation':False};p=SimpleNamespace(app=qt_application,store=SimpleNamespace(data=data),bridge=SimpleNamespace(wallpaper_entries=lambda:[]),screen=qt_application.primaryScreen(),host=SimpleNamespace(attach_photo_transition=lambda *_:True));transition=PhotoTransition(p);calls=[];request={'path':nextpath,'signature':[nextpath,'screen']}
    try:
        assert transition.start(previous,request,calls.append);pump(lambda:transition.finished and bool(calls));assert transition.view is not None
        transition.native_finished(request,True);assert transition.view is None
        assert transition.start(previous,request,calls.append);pump(lambda:len(calls)==2);transition.native_finished(request,True);assert transition.view is not None; pump(lambda:transition.view is None)
    finally:transition.close()
