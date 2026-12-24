use cpp::cpp;
use qmetaobject::*;
cpp! {{
 #include <QtQuick/QQuickPaintedItem>
 #include <QtGui/QPainter>
 #include <QtGui/QPainterPath>
}}
#[allow(non_snake_case)]
#[derive(QObject, Default)]
pub struct ClockText {
    base: qt_base_class!(trait QQuickPaintedItem),
    changed: qt_signal!(),
    text: qt_property!(QString;WRITE set_text NOTIFY changed),
    fontFamily: qt_property!(QString;WRITE set_family NOTIFY changed),
    baseFontSize: qt_property!(f64;WRITE set_size NOTIFY changed),
    strokeWidth: qt_property!(f64;WRITE set_stroke NOTIFY changed),
    color: qt_property!(QColor;WRITE set_color NOTIFY changed),
    strokeColor: qt_property!(QColor;WRITE set_stroke_color NOTIFY changed),
}
impl ClockText {
    fn set_text(&mut self, v: QString) {
        if self.text != v {
            self.text = v;
            self.touch();
        }
    }
    fn set_family(&mut self, v: QString) {
        if self.fontFamily != v {
            self.fontFamily = v;
            self.touch();
        }
    }
    fn set_size(&mut self, v: f64) {
        if self.baseFontSize != v {
            self.baseFontSize = v;
            self.touch();
        }
    }
    fn set_stroke(&mut self, v: f64) {
        if self.strokeWidth != v {
            self.strokeWidth = v;
            self.touch();
        }
    }
    fn set_color(&mut self, v: QColor) {
        if self.color != v {
            self.color = v;
            self.touch();
        }
    }
    fn set_stroke_color(&mut self, v: QColor) {
        if self.strokeColor != v {
            self.strokeColor = v;
            self.touch();
        }
    }
    fn touch(&mut self) {
        self.changed();
        (self as &dyn QQuickItem).update();
    }
}
impl QQuickItem for ClockText {}
impl QQuickPaintedItem for ClockText {
    fn paint(&mut self, p: &mut QPainter) {
        let obj = self.get_cpp_object();
        let text = &self.text;
        let family = &self.fontFamily;
        let size = self.baseFontSize;
        let width = self.strokeWidth;
        let color = &self.color;
        let outline = &self.strokeColor;
        cpp!(unsafe [obj as "QQuickPaintedItem*", p as "QPainter*", text as "QString const*", family as "QString const*", size as "double", width as "double", color as "QColor const*", outline as "QColor const*"] {
         if(text->isEmpty()||obj->width()<=0||obj->height()<=0)return;
         p->save();p->setRenderHint(QPainter::Antialiasing);
         QFont font(*family);font.setPixelSize(std::max(10,qRound(size)));font.setWeight(QFont::Light);
         QPainterPath path;path.addText(0,0,font,*text);auto bounds=path.boundingRect();
         if(bounds.isEmpty()){p->restore();return;}
         double stroke=std::clamp(width,0.0,12.0),padding=stroke+2;
         double scale=std::min({1.0,std::max(.01,(obj->width()-2*padding)/bounds.width()),std::max(.01,(obj->height()-2*padding)/bounds.height())});
         path=QTransform::fromScale(scale,scale).map(path);bounds=path.boundingRect();
         p->translate(padding-bounds.left(),(obj->height()-bounds.height())/2-bounds.top());
         if(stroke){QPen pen(*outline,stroke*2,Qt::SolidLine,Qt::RoundCap,Qt::RoundJoin);p->strokePath(path,pen);}
         p->fillPath(path,*color);p->restore();
        });
    }
}
pub fn register() {
    qml_register_type::<ClockText>(c"Hanroro.Clock", 1, 0, c"ClockText");
}
