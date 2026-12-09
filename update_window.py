"""A non-activating update notice, independent of the desktop wallpaper layer."""
import sys
from pathlib import Path
from PySide6.QtCore import QObject,QUrl,Qt
from PySide6.QtGui import QColor
from PySide6.QtQuick import QQuickView

class UpdateWindow(QObject):
    def __init__(self,bridge,assets_root,screen,parent=None):
        super().__init__(parent);self.bridge=bridge;self.root=Path(assets_root);self.screen=screen;self.view=None
        bridge.updateNoticeChanged.connect(self.sync);bridge.stateChanged.connect(self.sync)
    def sync(self):
        notice=self.bridge.updateNotice
        if not notice['visible'] or not self.bridge.desktop:
            if self.view:self.view.hide()
            return
        if self.view is None:
            v=QQuickView();self.view=v;v.setResizeMode(QQuickView.ResizeMode.SizeRootObjectToView)
            fmt=v.format();fmt.setAlphaBufferSize(8);v.setFormat(fmt);v.setColor(QColor('transparent'))
            v.setFlags(Qt.WindowType.Tool|Qt.WindowType.FramelessWindowHint|Qt.WindowType.WindowDoesNotAcceptFocus|Qt.WindowType.WindowStaysOnTopHint)
            v.setTitle('한로로 위젯 업데이트');v.rootContext().setContextProperty('bridge',self.bridge)
            v.setSource(QUrl.fromLocalFile(str(self.root/'qml/UpdateAnnouncement.qml')))
        v=self.view;screen=self.screen();g=screen.availableGeometry()
        # QML scales its content for small screens; the normal window stays 500 x 356.
        w=min(500,g.width()-24);h=min(356,g.height()-24);v.resize(max(1,w),max(1,h))
        v.setPosition(g.left()+12,g.bottom()+1-v.height()-12)
        if not v.isVisible():
            if sys.platform=='win32':
                import ctypes
                from ctypes import wintypes
                u=ctypes.WinDLL('user32',use_last_error=True)
                get=u.GetWindowLongPtrW if ctypes.sizeof(ctypes.c_void_p)==8 else u.GetWindowLongW
                put=u.SetWindowLongPtrW if ctypes.sizeof(ctypes.c_void_p)==8 else u.SetWindowLongW
                get.argtypes=[wintypes.HWND,ctypes.c_int];get.restype=ctypes.c_ssize_t
                put.argtypes=[wintypes.HWND,ctypes.c_int,ctypes.c_ssize_t];put.restype=ctypes.c_ssize_t
                hwnd=int(v.winId());put(hwnd,-20,get(hwnd,-20)|0x08000000|0x80) # NOACTIVATE | TOOLWINDOW
            v.show()
    def close(self):
        if self.view:self.view.hide();self.view.setSource(QUrl());self.view.deleteLater();self.view=None
