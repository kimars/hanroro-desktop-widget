"""Verify the standalone notification with the packaged Qt and Windows window styles."""
import sys,tempfile,time
from pathlib import Path
core=Path(sys.argv[1]).resolve();sys.path.insert(0,str(core))
from PySide6.QtWidgets import QApplication
from PySide6.QtCore import Qt
from backend import Bridge
from state import Store
from update_window import UpdateWindow
app=QApplication([])
with tempfile.TemporaryDirectory() as directory:
    b=Bridge(Store(Path(directory)),core/'assets');b.desktop=True
    window=UpdateWindow(b,core,app.primaryScreen)
    try:
        if sys.platform=='win32':
            import ctypes
            u=ctypes.WinDLL('user32');u.GetForegroundWindow.restype=ctypes.c_void_p
            foreground=u.GetForegroundWindow()
        b.updates.publish({'status':'available','version':'99.0.0'})
        until=time.monotonic()+.3
        while time.monotonic()<until:app.processEvents();time.sleep(.01)
        assert window.view and window.view.isVisible() and window.view.rootObject()
        assert window.view.flags() & Qt.WindowType.WindowStaysOnTopHint
        assert window.view.flags() & Qt.WindowType.WindowDoesNotAcceptFocus
        assert not window.view.errors()
        if sys.platform=='win32':assert u.GetForegroundWindow()==foreground,'Notification stole foreground focus'
        b.update_prompt.dismiss();assert not window.view.isVisible()
        print('Packaged update notification: independent window, foreground visibility, no activation and dismissal passed.',flush=True)
    finally:
        window.close();b.update_prompt.close();b.updates.close();b.media.close();b.telemetry_link.close();b.features_controller.close();b.media_importer.close();b.wallpaper_cache.close();b.writer.close()
