"""Exercise packaged clock controls and wallpaper crop without changing the desktop."""
import os,sys,tempfile
from pathlib import Path
from types import SimpleNamespace
core=Path(sys.argv[1]).resolve();sys.path.insert(0,str(core));os.environ.setdefault('QT_QPA_PLATFORM','offscreen');os.environ.setdefault('QT_QUICK_BACKEND','software')
from PySide6.QtWidgets import QApplication
from PySide6.QtCore import QObject,QDateTime,QDate,QTime
from main import Program
app=QApplication([])
with tempfile.TemporaryDirectory() as directory:
    p=Program(app,SimpleNamespace(data_dir=directory,render=None,smoke_run=False,preview=True))
    try:
        from panels import Settings
        original=Settings.layout_page
        def early_open(panel):
            assert p.bridge._settings is None and not hasattr(panel,'memo')
            p.settings(2);panel.show_section(2);original(panel)
        Settings.layout_page=early_open
        try:p.settings(2)
        finally:Settings.layout_page=original
        panel=p.bridge._settings;assert panel.memo is not None
        print('Packaged settings: early/repeated open before memo creation passed.',flush=True)
        root=p.preview.rootObject();clock=root.findChild(QObject,'clockTime')
        panel.clock_period.setCurrentIndex(2);panel.clock_seconds.setChecked(True);panel.clock_format.setCurrentIndex(1);root.setProperty('now',QDateTime(QDate(2026,12,5),QTime(13,30,20)));assert clock.property('text')=='1시 30분 20초'
        panel.clock_outline.setChecked(True);from PySide6.QtQml import QQmlExpression,QQmlEngine
        assert clock.property('strokeWidth')==1
        panel.clock_period.setCurrentIndex(0);panel.clock_format.setCurrentIndex(0);root.setProperty('now',QDateTime(QDate(2026,12,5),QTime(0,30,20)));assert clock.property('text')=='AM 12:30:20'
        panel.clock_cycle.setCurrentIndex(1);panel.clock_format.setCurrentIndex(1);panel.clock_loro.setChecked(False);root.setProperty('now',QDateTime(QDate(2026,12,5),QTime(23,30,20)));assert clock.property('text')=='23시 30분 20초'
        panel.clock_outline_width.setValue(6);assert clock.property('strokeWidth')==6
        panel.clock_cycle.setCurrentIndex(0);panel.clock_period.setCurrentIndex(1);root.setProperty('now',QDateTime(QDate(2026,12,5),QTime(23,30,20)));assert clock.property('text')=='오후 11시 30분 20초'
        panel.clock_time.setChecked(False);assert not clock.isVisible();assert not p.errors
        from wallpaper import render_wallpaper
        from PySide6.QtGui import QImage,QColor
        image=QImage(80,200,QImage.Format_RGB32);image.fill(QColor('#c78a53'));source=Path(directory)/'portrait.png';image.save(str(source));result=QImage(str(render_wallpaper(source,Path(directory)/'cache',size=(160,90),fit='fill')))
        assert result.pixelColor(0,0).name()=='#c78a53' and result.pixelColor(159,89).name()=='#c78a53'
        print('Packaged clock: 12/24-hour formats, Korean periods, adjustable stroke and visibility passed; portrait fill has no letterbox.',flush=True)
    finally:p.shutdown()
