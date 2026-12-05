"""One antialiased glyph path per clock update, with a real adjustable outer stroke."""
from PySide6.QtCore import Property,Signal,Qt
from PySide6.QtGui import QColor,QFont,QPainter,QPainterPath,QPen,QTransform
from PySide6.QtQuick import QQuickPaintedItem
from PySide6.QtQml import qmlRegisterType
class ClockItem(QQuickPaintedItem):
    changed=Signal()
    def __init__(self,parent=None):
        super().__init__(parent);self.setAntialiasing(True);self.values={'text':'','fontFamily':'sans-serif','baseFontSize':112.,'strokeWidth':0.,'color':QColor('white'),'strokeColor':QColor('black')}
        self.changed.connect(self.update)
    def prop(name,kind,notify):
        def get(self):return self.values[name]
        def put(self,value):
            if self.values[name]!=value:self.values[name]=value;self.changed.emit()
        return Property(kind,get,put,notify=notify)
    text=prop('text',str,changed);fontFamily=prop('fontFamily',str,changed);baseFontSize=prop('baseFontSize',float,changed);strokeWidth=prop('strokeWidth',float,changed);color=prop('color',QColor,changed);strokeColor=prop('strokeColor',QColor,changed)
    def paint(self,painter):
        if not self.text or self.width()<=0 or self.height()<=0:return
        painter.save()
        try:
            painter.setRenderHint(QPainter.Antialiasing);font=QFont(self.fontFamily);font.setPixelSize(max(10,round(self.baseFontSize)));font.setWeight(QFont.Light)
            path=QPainterPath();path.addText(0,0,font,self.text);bounds=path.boundingRect()
            if bounds.isEmpty():return
            stroke=max(0.,min(12.,self.strokeWidth));padding=stroke+2;scale=min(1.,max(.01,(self.width()-2*padding)/bounds.width()),max(.01,(self.height()-2*padding)/bounds.height()))
            path=QTransform.fromScale(scale,scale).map(path);bounds=path.boundingRect();painter.translate(padding-bounds.left(),(self.height()-bounds.height())/2-bounds.top())
            if stroke:
                pen=QPen(self.strokeColor,stroke*2,Qt.SolidLine,Qt.RoundCap,Qt.RoundJoin);painter.strokePath(path,pen)
            painter.fillPath(path,self.color)
        finally:painter.restore()
qmlRegisterType(ClockItem,'Hanroro.Clock',1,0,'ClockText')
