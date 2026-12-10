"""Check bundled Chromium and the inline player without downloading or playing media."""
import os,sys,time,tempfile
from pathlib import Path
core=Path(sys.argv[1]).resolve();sys.path.insert(0,str(core))
qt=core/'Lib/site-packages/PySide6'
if sys.platform=='win32':
    os.environ['QTWEBENGINEPROCESS_PATH']=str(qt/'QtWebEngineProcess.exe')
    os.environ['QTWEBENGINE_RESOURCES_PATH']=str(qt/'resources')
    os.environ['QTWEBENGINE_LOCALES_PATH']=str(qt/'translations/qtwebengine_locales')
from PySide6.QtWebEngineQuick import QtWebEngineQuick
QtWebEngineQuick.initialize()
from PySide6.QtWidgets import QApplication
from PySide6.QtCore import QUrl
from PySide6.QtQuick import QQuickView
from backend import Bridge
from state import Store
app=QApplication([])
with tempfile.TemporaryDirectory() as directory:
    b=Bridge(Store(Path(directory)),core/'assets');ready=[];b.hanroroPlayerLoaded.connect(lambda:ready.append(True))
    view=QQuickView();view.setResizeMode(QQuickView.SizeRootObjectToView);view.resize(480,270);view.rootContext().setContextProperty('bridge',b)
    try:
        assert len(b.hanroroAlbums)>=20
        b._hanroro_url='about:blank';view.setSource(QUrl.fromLocalFile(str(core/'qml/LibraryPlayer.qml')));view.show()
        until=time.monotonic()+12
        while not ready and time.monotonic()<until:app.processEvents();time.sleep(.01)
        assert view.rootObject() is not None and not view.errors(),[e.toString() for e in view.errors()]
        assert ready,'Bundled inline browser did not load'
        print('Packaged Hanroro library: catalog, inline Chromium resources and player page loaded; no external media download.',flush=True)
    finally:
        view.hide();view.setSource(QUrl());b.closeHanroro();b.update_prompt.close();b.updates.close();b.media.close();b.telemetry_link.close();b.features_controller.close();b.media_importer.close();b.wallpaper_cache.close();b.writer.close()
