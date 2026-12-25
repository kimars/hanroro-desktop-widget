#pragma once
// Painted app controls. Native Qt range, focus and accessibility behavior stays intact.
static bool originalDark(const QWidget*w){for(auto*p=w;p;p=p->parentWidget())if(p->property("darkTheme").isValid())return p->property("darkTheme").toBool();return false;}
class OriginalScrollBar:public QScrollBar {
 bool hovered_=false,dragging_=false;int grab_=0;
 int coordinate(const QPoint&p)const{return orientation()==Qt::Vertical?p.y():p.x();}
 QRect thumb()const{
  int length=(orientation()==Qt::Vertical?height():width())-8;
  if(length<=0||maximum()<=minimum())return {};
  int size=std::clamp(qRound(length*double(pageStep())/(maximum()-minimum()+std::max(1,pageStep()))),std::min(28,length),length);
  int at=4+qRound((length-size)*double(sliderPosition()-minimum())/std::max(1,maximum()-minimum()));
  return orientation()==Qt::Vertical?QRect(2,at,width()-4,size):QRect(at,2,size,height()-4);
 }
 void moveTo(int coordinate){int length=(orientation()==Qt::Vertical?height():width())-8;auto t=thumb();int size=orientation()==Qt::Vertical?t.height():t.width();if(length>size)setSliderPosition(minimum()+qRound(double(coordinate-4-grab_)/(length-size)*(maximum()-minimum())));}
 public:
 explicit OriginalScrollBar(Qt::Orientation o,QWidget*p=nullptr):QScrollBar(o,p){setMouseTracking(true);setCursor(Qt::ArrowCursor);setAttribute(Qt::WA_OpaquePaintEvent,false);if(o==Qt::Vertical)setFixedWidth(12);else setFixedHeight(12);}
 QSize sizeHint()const override{return orientation()==Qt::Vertical?QSize(12,80):QSize(80,12);}
 protected:
 void paintEvent(QPaintEvent*)override{QPainter p(this);p.setRenderHint(QPainter::Antialiasing);auto r=thumb();if(r.isEmpty())return;p.setPen(Qt::NoPen);p.setBrush(originalDark(this)?QColor(dragging_||hovered_?"#8caee2":"#5f7da8"):QColor(dragging_||hovered_?"#376bb5":"#6f8eb8"));p.drawRoundedRect(r,4,4);}
 void enterEvent(QEnterEvent*)override{hovered_=true;update();}
 void leaveEvent(QEvent*)override{hovered_=false;update();}
 void mousePressEvent(QMouseEvent*e)override{if(e->button()!=Qt::LeftButton){e->ignore();return;}auto t=thumb();if(t.isEmpty())return;dragging_=true;setSliderDown(true);grab_=t.contains(e->position().toPoint())?coordinate(e->position().toPoint())-(orientation()==Qt::Vertical?t.y():t.x()):(orientation()==Qt::Vertical?t.height():t.width())/2;moveTo(coordinate(e->position().toPoint()));update();e->accept();}
 void mouseMoveEvent(QMouseEvent*e)override{if(dragging_){moveTo(coordinate(e->position().toPoint()));e->accept();}}
 void mouseReleaseEvent(QMouseEvent*e)override{if(dragging_){dragging_=false;setSliderDown(false);update();e->accept();}}
};
static void originalScrollBars(QAbstractScrollArea*w){if(!dynamic_cast<OriginalScrollBar*>(w->verticalScrollBar()))w->setVerticalScrollBar(new OriginalScrollBar(Qt::Vertical,w));if(!dynamic_cast<OriginalScrollBar*>(w->horizontalScrollBar()))w->setHorizontalScrollBar(new OriginalScrollBar(Qt::Horizontal,w));}
class OriginalScrollArea:public QScrollArea {
 public:
 explicit OriginalScrollArea(QWidget*p=nullptr):QScrollArea(p){originalScrollBars(this);}
 void resetToTop(){verticalScrollBar()->setValue(0);horizontalScrollBar()->setValue(0);}
 protected:
 void wheelEvent(QWheelEvent*e)override{auto*b=verticalScrollBar();int delta=!e->pixelDelta().isNull()?e->pixelDelta().y():qRound(e->angleDelta().y()/120.0*72);int target=std::clamp(b->value()-delta,b->minimum(),b->maximum());if(!delta||target==b->value()){e->ignore();return;}b->setValue(target);e->accept();}
};
class OriginalOptionDelegate:public QStyledItemDelegate {
 public:using QStyledItemDelegate::QStyledItemDelegate;
 QSize sizeHint(const QStyleOptionViewItem&,const QModelIndex&)const override{return {180,40};}
 void paint(QPainter*p,const QStyleOptionViewItem&o,const QModelIndex&i)const override{
  bool dark=originalDark(o.widget),active=o.state&(QStyle::State_Selected|QStyle::State_MouseOver);p->save();p->setRenderHint(QPainter::Antialiasing);auto r=o.rect.adjusted(3,2,-3,-2);p->setPen(Qt::NoPen);if(active){p->setBrush(dark?QColor("#243f67"):QColor("#e8f0ff"));p->drawRoundedRect(r,8,8);}p->setPen(dark?QColor("#e2edff"):QColor("#253e61"));p->drawText(r.adjusted(12,0,-34,0),Qt::AlignVCenter,p->fontMetrics().elidedText(i.data().toString(),Qt::ElideRight,r.width()-48));if(o.state&QStyle::State_Selected){QPainterPath check;int x=r.right()-22,y=r.center().y();check.moveTo(x-3,y);check.lineTo(x,y+3);check.lineTo(x+6,y-4);p->setPen(QPen(dark?QColor("#9fc1ff"):QColor("#3166bd"),2,Qt::SolidLine,Qt::RoundCap,Qt::RoundJoin));p->drawPath(check);}p->restore();
 }
};
class OriginalSelectPopup:public QFrame {
 public:explicit OriginalSelectPopup(QWidget*p):QFrame(p,Qt::Popup|Qt::FramelessWindowHint){setAttribute(Qt::WA_TranslucentBackground);setAccessibleName("선택 메뉴");}
 protected:void paintEvent(QPaintEvent*)override{QPainter p(this);p.setRenderHint(QPainter::Antialiasing);p.setBrush(originalDark(this)?QColor("#17273e"):QColor("#ffffff"));p.setPen(QPen(originalDark(this)?QColor("#385074"):QColor("#c9d9f0")));p.drawRoundedRect(QRectF(rect()).adjusted(.5,.5,-.5,-.5),12,12);}
};
class OriginalSelect:public QComboBox {
 QPointer<OriginalSelectPopup> popup_;QListView*options_=nullptr;bool hovered_=false;
 public:
 explicit OriginalSelect(QWidget*p=nullptr):QComboBox(p){setCursor(Qt::PointingHandCursor);setMinimumHeight(42);setSizePolicy(QSizePolicy::Expanding,QSizePolicy::Fixed);}
 QSize sizeHint()const override{auto s=QComboBox::sizeHint();return {std::max(130,s.width()),42};}
 QListView* options()const{return options_;}
 void showPopup()override{
  if(!count()||!isEnabled())return;
  if(!popup_){popup_=new OriginalSelectPopup(this);auto*layout=new QVBoxLayout(popup_);layout->setContentsMargins(6,6,6,6);options_=new QListView(popup_);options_->setItemDelegate(new OriginalOptionDelegate(options_));options_->setMouseTracking(true);options_->setEditTriggers(QAbstractItemView::NoEditTriggers);options_->setHorizontalScrollBarPolicy(Qt::ScrollBarAlwaysOff);originalScrollBars(options_);layout->addWidget(options_);auto choose=[this](const QModelIndex&i){if(i.isValid()){setCurrentIndex(i.row());hidePopup();setFocus(Qt::OtherFocusReason);}};QObject::connect(options_,&QListView::clicked,this,choose);QObject::connect(options_,&QListView::activated,this,choose);}
  options_->setModel(model());options_->setModelColumn(modelColumn());options_->setCurrentIndex(model()->index(currentIndex(),modelColumn()));options_->setFont(font());options_->setAccessibleName(accessibleName()+" 목록");options_->setStyleSheet("QListView {background:transparent;border:0;outline:0;padding:0;} QListView::item {border:0;padding:0;} ");
  auto available=screen()->availableGeometry();int w=std::min(std::max(width(),180),available.width()-16),h=std::min(count()*40+12,300);auto point=mapToGlobal(QPoint(0,height()+5));if(point.y()+h>available.bottom()-8)point.setY(mapToGlobal(QPoint(0,0)).y()-h-5);point.setX(std::clamp(point.x(),available.left()+8,available.right()-w-7));popup_->setGeometry(point.x(),std::clamp(point.y(),available.top()+8,available.bottom()-h-7),w,h);popup_->show();options_->scrollTo(options_->currentIndex());options_->setFocus();update();
 }
 void hidePopup()override{if(popup_)popup_->hide();QComboBox::hidePopup();update();}
 protected:
 void paintEvent(QPaintEvent*)override{
  bool dark=originalDark(this),open=popup_&&popup_->isVisible();QPainter p(this);p.setRenderHint(QPainter::Antialiasing);p.setOpacity(isEnabled()?1.:.45);p.setBrush(dark?QColor("#16263e"):QColor("#fbfdff"));p.setPen(QPen(hasFocus()||open?QColor("#4380db"):hovered_?QColor("#91b0da"):dark?QColor("#6885ad"):QColor("#7897c1"),hasFocus()||open?1.5:1));p.drawRoundedRect(QRectF(rect()).adjusted(1,1,-1,-1),10,10);p.setPen(dark?QColor("#e1ecff"):QColor("#263e5f"));if(!isEditable())p.drawText(rect().adjusted(14,0,-38,0),Qt::AlignVCenter,fontMetrics().elidedText(currentText(),Qt::ElideRight,width()-54));QPainterPath arrow;int x=width()-23,y=height()/2;arrow.moveTo(x-4,y-2);arrow.lineTo(x,y+2);arrow.lineTo(x+4,y-2);p.setPen(QPen(dark?QColor("#9ebbea"):QColor("#5877a4"),1.7,Qt::SolidLine,Qt::RoundCap,Qt::RoundJoin));p.drawPath(arrow);
 }
 void enterEvent(QEnterEvent*)override{hovered_=true;update();}
 void leaveEvent(QEvent*)override{hovered_=false;update();}
 void wheelEvent(QWheelEvent*e)override{e->ignore();}
};
class OriginalNavigationDelegate:public QStyledItemDelegate {
 public:using QStyledItemDelegate::QStyledItemDelegate;
 QSize sizeHint(const QStyleOptionViewItem&,const QModelIndex&)const override{return {170,38};}
 void paint(QPainter*p,const QStyleOptionViewItem&o,const QModelIndex&i)const override{bool dark=originalDark(o.widget),selected=o.state&QStyle::State_Selected,hover=o.state&QStyle::State_MouseOver;auto r=o.rect.adjusted(0,2,0,-2);QColor ink=selected?QColor("#ffffff"):dark?QColor("#aec4e8"):QColor("#4b668d");p->save();p->setRenderHint(QPainter::Antialiasing);p->setPen(Qt::NoPen);if(selected||hover){p->setBrush(selected?QColor("#326bc4"):dark?QColor("#243957"):QColor("#dde9fc"));p->drawRoundedRect(r,6,6);}auto icon=qvariant_cast<QIcon>(i.data(Qt::DecorationRole));auto pix=icon.pixmap(18,18);if(!pix.isNull()){QPainter tint(&pix);tint.setCompositionMode(QPainter::CompositionMode_SourceIn);tint.fillRect(pix.rect(),ink);tint.end();p->drawPixmap(r.left()+13,r.center().y()-9,pix);}p->setPen(ink);p->drawText(r.adjusted(43,0,-8,0),Qt::AlignVCenter,i.data().toString());p->restore();}
};

class OriginalElideLabel:public QLabel {
 public:using QLabel::QLabel;
 QSize minimumSizeHint()const override{return {0,22};}
 QSize sizeHint()const override{return {120,22};}
 protected:void paintEvent(QPaintEvent*)override{QPainter p(this);p.setFont(font());p.setPen(palette().color(QPalette::WindowText));p.drawText(rect(),Qt::AlignVCenter,fontMetrics().elidedText(text(),Qt::ElideRight,width()));}
};
static void originalRequestDelete(const QString&name,int row){if(row<0)return;QTimer::singleShot(0,qApp,[name,row](){if(QMessageBox::question(QApplication::activeWindow(),"목록에서 삭제","선택한 항목을 목록에서 제거할까요? 원본 파일은 유지됩니다.",QMessageBox::Yes|QMessageBox::Cancel,QMessageBox::Cancel)==QMessageBox::Yes)originalPost("settingsDelete",QJsonArray{name,row});});}
class OriginalReorderList:public QListWidget {
 public:using QListWidget::QListWidget;
 protected:
 void dropEvent(QDropEvent*e)override{QSignalBlocker blocker(this);QListWidget::dropEvent(e);if(!e->isAccepted())return;QJsonArray order;for(int i=0;i<count();++i)order.append(item(i)->data(Qt::UserRole+4).toInt());originalPost("settingsReorder",QJsonArray{objectName(),order,currentRow()});}
 void keyPressEvent(QKeyEvent*e)override{if(e->key()==Qt::Key_Delete&&currentRow()>=0){originalRequestDelete(objectName(),currentRow());e->accept();}else QListWidget::keyPressEvent(e);}
};

class OriginalResponsiveRow:public QWidget {
 public:using QWidget::QWidget;
 QSize minimumSizeHint()const override{return {0,32};}
 protected:void resizeEvent(QResizeEvent*e)override{QWidget::resizeEvent(e);if(auto*box=qobject_cast<QBoxLayout*>(layout())){auto direction=width()<390?QBoxLayout::TopToBottom:QBoxLayout::LeftToRight;if(box->direction()!=direction){box->setDirection(direction);setMinimumHeight(direction==QBoxLayout::TopToBottom?78:36);box->invalidate();updateGeometry();}}}
};

// A lightweight layout preview: no Qt Quick frame capture or GPU readback.
class OriginalDesktopPreview:public QWidget {
 QJsonObject model_;QPixmap photo_;QString path_;
 public:using QWidget::QWidget;
 void sync(const QJsonObject&model){if(model_==model)return;model_=model;QString path=model.value("background").toString();if(path_!=path){path_=path;QImageReader reader(path);auto size=reader.size();if(size.isValid())reader.setScaledSize(size.scaled(800,450,Qt::KeepAspectRatio));photo_=QPixmap::fromImage(reader.read());}update();}
 QSize sizeHint()const override{return {188,126};}
 QSize minimumSizeHint()const override{return {0,80};}
 protected:void paintEvent(QPaintEvent*)override{
  QPainter p(this);p.setRenderHint(QPainter::Antialiasing);p.setRenderHint(QPainter::SmoothPixmapTransform);auto canvas=QSizeF(1600,900).scaled(QSizeF(width()-8,height()-8),Qt::KeepAspectRatio);QRectF frame((width()-canvas.width())/2,(height()-canvas.height())/2,canvas.width(),canvas.height());p.setClipRect(frame);p.fillRect(frame,QColor("#152439"));if(!photo_.isNull()){auto fit=model_.value("fit").toString()=="fit"?Qt::KeepAspectRatio:Qt::KeepAspectRatioByExpanding;QSizeF scaled=QSizeF(photo_.size()).scaled(frame.size(),fit);QRectF dest(frame.center().x()-scaled.width()/2,frame.center().y()-scaled.height()/2,scaled.width(),scaled.height());p.drawPixmap(dest,photo_,QRectF(photo_.rect()));}p.fillRect(frame,QColor(0,0,0,qRound(model_.value("dim").toDouble()*255)));p.translate(frame.topLeft());p.scale(canvas.width()/1600,canvas.height()/900);
  auto widgets=model_.value("widgets").toObject(),appearance=model_.value("appearance").toObject();for(const auto&v:model_.value("specs").toArray()){auto spec=v.toObject();QString key=spec.value("key").toString();if(key=="photos"||key=="visualizer")continue;auto item=widgets.value(key).toObject();if(!item.value("visible").toBool())continue;auto colors=appearance.value(key).toObject();double scale=item.value("scale").toDouble(1);QRectF box(item.value("x").toDouble(),item.value("y").toDouble(),spec.value("width").toDouble()*scale,spec.value("height").toDouble()*scale);p.save();p.setPen(Qt::NoPen);QColor surface(colors.value("solid").toString());surface.setAlphaF(model_.value("opacity").toDouble(.9));if(key!="clock"){p.setBrush(surface);p.drawRoundedRect(box,20,20);}p.setPen(QColor(colors.value("ink").toString()));QFont font=this->font();font.setPixelSize(qRound((key=="clock"?84:25)*scale));p.setFont(font);p.drawText(box.adjusted(14,12,-10,-12),Qt::AlignLeft|Qt::AlignTop,key=="clock"?model_.value("clock").toString():spec.value("title").toString());p.restore();}
 }
};
