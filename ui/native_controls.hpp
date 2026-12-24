#pragma once
// Qt widget interop for the preserved UI. Application state and actions are Rust.

 #include <QtWidgets/QtWidgets>
 #include <QtUiTools/QUiLoader>
 #include <QtCore/QJsonDocument>
 #include <QtCore/QJsonObject>
 #include <QtCore/QJsonArray>
 #include <QtCore/QBuffer>
 #include <QtCore/QMimeData>
 #include <QtGui/QDragEnterEvent>
 #include <QtGui/QDropEvent>
 #include <QtGui/QMouseEvent>
 #include <QtGui/QPainterPath>
 #include <QtGui/QDesktopServices>
 #include <QtGui/QImageReader>
 #include <QtMultimedia/QMediaPlayer>
 #include <QtMultimedia/QAudioOutput>
 #include <functional>
 #include <cmath>

 static QPointer<QObject> originalBridge;
 static void originalPost(const QString &method,const QJsonArray &args) {
  QPointer<QObject> target=originalBridge;
  QTimer::singleShot(0,[target,method,args](){if(!target)return;QString result;QString arguments=QString::fromUtf8(QJsonDocument(args).toJson(QJsonDocument::Compact));QMetaObject::invokeMethod(target,"command",Qt::DirectConnection,Q_RETURN_ARG(QString,result),Q_ARG(QString,method),Q_ARG(QString,arguments));});
 }
 static void originalEvent(QWidget*w,const QString&signal,const QJsonValue&value=QJsonValue(),const QJsonObject&extra=QJsonObject()) {
  originalPost("settingsEvent",QJsonArray{w->objectName(),signal,value,extra});
 }
#include "native_widgets.hpp"
#include "native_dialogs.hpp"
#include "native_lists.hpp"
 class OriginalAnimatedButton:public QPushButton {
  double scale_=1.;QVariantAnimation animation_;
 public:
  explicit OriginalAnimatedButton(QWidget*p=nullptr):QPushButton(p){animation_.setEasingCurve(QEasingCurve::OutCubic);QObject::connect(&animation_,&QVariantAnimation::valueChanged,this,[this](const QVariant&v){scale_=v.toDouble();update();});QObject::connect(this,&QPushButton::pressed,this,[this](){animate(.96,70);});QObject::connect(this,&QPushButton::released,this,[this](){animate(1.,180);});}
  void animate(double v,int ms){animation_.stop();animation_.setStartValue(scale_);animation_.setEndValue(v);animation_.setDuration(ms);animation_.start();}
  void paintEvent(QPaintEvent*)override{QStylePainter p(this);p.translate(width()/2.,height()/2.);p.scale(scale_,scale_);p.translate(-width()/2.,-height()/2.);QStyleOptionButton option;initStyleOption(&option);p.drawControl(QStyle::CE_PushButton,option);}
 };
 class OriginalToggle:public QCheckBox {
  double position_=0.;QVariantAnimation animation_;
 public:
  explicit OriginalToggle(QWidget*p=nullptr):QCheckBox(p){setCursor(Qt::PointingHandCursor);setFixedHeight(38);animation_.setDuration(150);QObject::connect(&animation_,&QVariantAnimation::valueChanged,this,[this](const QVariant&v){position_=v.toDouble();update();});QObject::connect(this,&QCheckBox::toggled,this,[this](bool checked){animation_.stop();animation_.setStartValue(position_);animation_.setEndValue(checked?1.:0.);animation_.start();});}
  void syncChecked(bool checked){bool changed=isChecked()!=checked;setChecked(checked);if(changed){animation_.stop();animation_.setStartValue(position_);animation_.setEndValue(checked?1.:0.);animation_.start();}}
  QSize sizeHint()const override{return QSize(fontMetrics().horizontalAdvance(text())+64,38);}
  bool hitButton(const QPoint&p)const override{return rect().contains(p);}
  void paintEvent(QPaintEvent*)override{QPainter p(this);p.setRenderHint(QPainter::Antialiasing);p.setOpacity(isEnabled()?1.:.45);p.setPen(Qt::NoPen);p.setBrush(position_>.5?QColor(originalDark(this)?"#83b0f7":"#3977cd"):QColor(originalDark(this)?"#415b80":"#c7d6ec"));p.drawRoundedRect(QRectF(0,7,40,24),12,12);p.setBrush(Qt::white);p.drawEllipse(QRectF(3+16*position_,10,18,18));p.setPen(palette().color(foregroundRole()));p.drawText(QRectF(52,0,width()-52,38),Qt::AlignVCenter,text());}
 };
 class OriginalNumber:public QLineEdit {
 public:
  double value_=0.,min_=0.,max_=99.,step_=1.;int decimals_=2;std::function<void(double)> onValue;
  explicit OriginalNumber(QWidget*p=nullptr):QLineEdit(p){setAlignment(Qt::AlignCenter);setFixedSize(86,38);QObject::connect(this,&QLineEdit::editingFinished,this,[this](){commit();});}
  void configure(const QJsonObject&o){min_=o.value("_min").toDouble(0.);max_=o.value("_max").toDouble(99.);step_=o.value("_step").toDouble(1.);decimals_=o.value("_decimals").toInt(2);auto*v=new QDoubleValidator(min_,max_,decimals_,this);v->setLocale(QLocale::c());v->setNotation(QDoubleValidator::StandardNotation);setValidator(v);setNumber(o.value("_value").toDouble());}
  void setNumber(double v,bool notify=false){double unit=std::pow(10.,decimals_);v=std::round(std::clamp(v,min_,max_)*unit)/unit;bool changed=v!=value_;value_=v;setText(QString::number(v,'f',decimals_));if(changed&&notify&&onValue)onValue(v);}
  void commit(){bool ok=false;double v=text().toDouble(&ok);setNumber(ok?v:value_,true);}
  void step(int direction){commit();setNumber(value_+direction*step_,true);}
  void keyPressEvent(QKeyEvent*e)override{if(e->key()==Qt::Key_Up){step(1);e->accept();}else if(e->key()==Qt::Key_Down){step(-1);e->accept();}else QLineEdit::keyPressEvent(e);}
 };
 class OriginalPreview:public QLabel {
 public:using QLabel::QLabel;
  void paintEvent(QPaintEvent*)override{QPainter p(this);p.setRenderHint(QPainter::Antialiasing);p.setRenderHint(QPainter::SmoothPixmapTransform);p.setPen(Qt::NoPen);p.setBrush(QColor(originalDark(this)?"#203857":"#edf3fd"));p.drawRoundedRect(QRectF(rect()),12,12);auto pix=pixmap();if(!pix.isNull()){auto size=pix.size().scaled(std::max(1,width()-16),std::max(1,height()-16),Qt::KeepAspectRatio);QRectF dest((width()-size.width())/2.,(height()-size.height())/2.,size.width(),size.height());p.drawPixmap(dest,pix,QRectF(pix.rect()));}}
 };
 class OriginalUpload:public QFrame {
 public:
  QStringList filters_;bool multiple_=false;
  explicit OriginalUpload(QWidget*p=nullptr):QFrame(p){setAcceptDrops(true);setCursor(Qt::PointingHandCursor);}
  QStringList valid(const QList<QUrl>&urls){QStringList paths;for(const auto&u:urls){QString p=u.toLocalFile();if(QFileInfo(p).isFile()&&(filters_.isEmpty()||filters_.contains("."+QFileInfo(p).suffix().toLower())))paths<<p;}if(!multiple_&&paths.size()>1)paths=paths.mid(0,1);return paths;}
  void send(const QStringList&paths){if(!paths.isEmpty())originalPost("settingsFiles",QJsonArray{objectName(),QJsonArray::fromStringList(paths)});}
  void highlight(bool active){setProperty("dragging",active);style()->unpolish(this);style()->polish(this);}
  void mousePressEvent(QMouseEvent*e)override{if(e->button()!=Qt::LeftButton){QFrame::mousePressEvent(e);return;}QPointer<OriginalUpload> self(this);QTimer::singleShot(0,[self](){if(!self)return;QStringList patterns;for(const auto&ext:self->filters_)patterns<<"*"+ext;QString filter="지원 파일 ("+(patterns.isEmpty()?QString("*"):patterns.join(' '))+");;모든 파일 (*)";QStringList paths=self->multiple_?QFileDialog::getOpenFileNames(self,"파일 선택",{},filter):QStringList{QFileDialog::getOpenFileName(self,"파일 선택",{},filter)};QList<QUrl> urls;for(const auto&p:paths)if(!p.isEmpty())urls<<QUrl::fromLocalFile(p);self->send(self->valid(urls));});e->accept();}
  void dragEnterEvent(QDragEnterEvent*e)override{if(e->mimeData()->hasUrls()&&!valid(e->mimeData()->urls()).isEmpty()){highlight(true);e->acceptProposedAction();}}
  void dragLeaveEvent(QDragLeaveEvent*)override{highlight(false);}
  void dropEvent(QDropEvent*e)override{highlight(false);auto paths=valid(e->mimeData()->urls());if(!paths.isEmpty()){send(paths);e->acceptProposedAction();}}
 };
 class OriginalLoader:public QUiLoader {
 public:
  using QUiLoader::QUiLoader;
  QWidget*createWidget(const QString&cls,QWidget*p=nullptr,const QString&name={})override{
   QWidget*w=nullptr;
   if(cls=="Settings")w=new QDialog(p);
   else if(cls=="QComboBox")w=new OriginalSelect(p);
   else if(cls=="QScrollArea")w=new OriginalScrollArea(p);
   else if(cls=="AnimatedButton")w=new OriginalAnimatedButton(p);
   else if(cls=="ToggleSwitch")w=new OriginalToggle(p);
   else if(cls=="NumberField")w=new OriginalNumber(p);
   else if(cls=="AspectPreview")w=new OriginalPreview(p);
   else if(cls=="UploadTile")w=new OriginalUpload(p);
   else if(cls=="Stepper")w=new QWidget(p);
   else if(cls=="DatePickerButton")w=new QPushButton(p);
   else w=QUiLoader::createWidget(cls,p,name);
   if(w){w->setObjectName(name);w->setProperty("originalClass",cls);}return w;
  }
 };
 struct OriginalSettings {
  QPointer<QDialog> root;QJsonObject controls;QString assets;
  QWidget*widget(QString name){auto names=controls.value("names").toObject();name=names.value(name).toString(name);if(!root)return nullptr;if(name==root->objectName())return root;return root->findChild<QWidget*>(name);}
  OriginalNumber*number(QWidget*w){if(auto*n=dynamic_cast<OriginalNumber*>(w))return n;if(w)for(auto*c:w->findChildren<QLineEdit*>())if(auto*n=dynamic_cast<OriginalNumber*>(c))return n;return nullptr;}
  void connectWidgets(){
   auto meta=controls.value("metadata").toObject();
   // Replacing a scrollbar deletes the old widget. Do this before taking the
   // widget snapshot used for event wiring so it cannot contain freed bars.
   for(auto*scroll:root->findChildren<QAbstractScrollArea*>())originalScrollBars(scroll);
   for(auto*w:root->findChildren<QWidget*>()){
    if(auto*button=qobject_cast<QAbstractButton*>(w);button&&button->property("disclosureTarget").isValid()){QPointer<QWidget> body=root->findChild<QWidget*>(button->property("disclosureTarget").toString());QString title=button->text().chopped(1).trimmed();QObject::connect(button,&QAbstractButton::toggled,button,[body,button,title](bool open){if(body)body->setVisible(open);button->setText(title+(open?"  −":"  +"));});}
    auto props=meta.value(w->objectName()).toObject();
    if(auto*n=dynamic_cast<OriginalNumber*>(w)){n->configure(props);if(w->parentWidget()&&w->parentWidget()->property("originalClass")=="Stepper"){QPointer<QWidget> parent=w->parentWidget();n->onValue=[parent](double v){if(parent)originalEvent(parent,"valueChanged",v);};for(auto*b:parent->findChildren<QPushButton*>(QString(),Qt::FindDirectChildrenOnly)){b->setFixedSize(32,38);b->setStyleSheet("padding:0;");int direction=b->text().contains('+')?1:-1;QObject::connect(b,&QPushButton::clicked,n,[n,direction](){n->step(direction);});}}}
    if(auto*u=dynamic_cast<OriginalUpload*>(w)){for(const auto&f:props.value("filters").toArray())u->filters_<<f.toString();u->multiple_=props.value("multiple").toBool();if(auto*mark=u->findChild<QLabel*>())mark->setPixmap(QIcon(assets+"/icons/dark/plus.svg").pixmap(22,22));}
    if(auto*c=qobject_cast<QComboBox*>(w)){auto items=props.value("items").toArray();for(int i=0;i<items.size()&&i<c->count();++i)c->setItemData(i,items.at(i).toObject().value("data").toVariant());QObject::connect(c,qOverload<int>(&QComboBox::currentIndexChanged),c,[c](int i){originalEvent(c,"currentIndexChanged",i,QJsonObject{{"data",QJsonValue::fromVariant(c->currentData())},{"text",c->currentText()}});});QObject::connect(c,&QComboBox::currentTextChanged,c,[c](const QString&text){originalEvent(c,"currentTextChanged",text,QJsonObject{{"data",QJsonValue::fromVariant(c->currentData())}});});}
    if(w->property("originalClass")=="DatePickerButton"){auto*b=qobject_cast<QPushButton*>(w);b->setProperty("dateISO",QDate::currentDate().toString(Qt::ISODate));b->setText(QDate::currentDate().toString("yyyy.MM.dd"));QObject::connect(b,&QPushButton::clicked,b,[this,b](){originalDate(b,assets);});}
    if(auto*b=qobject_cast<QAbstractButton*>(w)){QObject::connect(b,&QAbstractButton::clicked,b,[b](bool checked){originalEvent(b,"clicked",checked);});QObject::connect(b,&QAbstractButton::toggled,b,[b](bool checked){originalEvent(b,"toggled",checked);});}
    if(auto*l=qobject_cast<QLineEdit*>(w)){QObject::connect(l,&QLineEdit::textEdited,l,[l](const QString&v){originalEvent(l,"textEdited",v);});QObject::connect(l,&QLineEdit::textChanged,l,[l](const QString&v){originalEvent(l,"textChanged",v);});}
    if(auto*p=qobject_cast<QPlainTextEdit*>(w))QObject::connect(p,&QPlainTextEdit::textChanged,p,[p](){originalEvent(p,"textChanged",p->toPlainText());});
    if(auto*s=qobject_cast<QSlider*>(w))QObject::connect(s,&QSlider::valueChanged,s,[s](int v){originalEvent(s,"valueChanged",v);});
    if(auto*l=qobject_cast<QListWidget*>(w)){QObject::connect(l,&QListWidget::currentRowChanged,l,[l](int v){originalEvent(l,"currentRowChanged",v);});QObject::connect(l,&QListWidget::itemClicked,l,[l](QListWidgetItem*){originalEvent(l,"itemClicked",l->currentRow());});QObject::connect(l,&QListWidget::itemDoubleClicked,l,[l](QListWidgetItem*){originalEvent(l,"itemDoubleClicked",l->currentRow());});}
   }
  }
  bool load(QString directory){
   directory=QDir::fromNativeSeparators(directory);
   qWarning()<<"Settings load begin"<<QCoreApplication::instance()<<qobject_cast<QGuiApplication*>(QCoreApplication::instance())<<QThread::currentThreadId();
   assets=directory+"/assets";QFile manifest(directory+"/ui/settings-controls.json");if(!manifest.open(QIODevice::ReadOnly))return false;auto manifestBytes=manifest.readAll();manifestBytes.replace("@ASSETS@",assets.toUtf8());controls=QJsonDocument::fromJson(manifestBytes).object();
   QFile form(directory+"/ui/settings.ui");if(!form.open(QIODevice::ReadOnly))return false;QByteArray bytes=form.readAll();bytes.replace("@ASSETS@",assets.toUtf8());bytes.replace("@ROOT@",directory.toUtf8());bytes.replace("@VERSION@",QCoreApplication::applicationVersion().toUtf8());QBuffer buffer(&bytes);buffer.open(QIODevice::ReadOnly);OriginalLoader loader;loader.clearPluginPaths();qWarning()<<"Settings loader ready"<<QCoreApplication::instance();root=qobject_cast<QDialog*>(loader.load(&buffer));if(!root){qWarning()<<"Original settings UI load failed:"<<loader.errorString();return false;}
   qWarning()<<"Settings form loaded"<<QCoreApplication::instance();root->setStyleSheet(root->styleSheet());root->setWindowTitle("한로로 설정");
#ifdef Q_OS_WIN
   QFont f("NanumSquareRound",10);f.setStyleStrategy(QFont::StyleStrategy(QFont::PreferAntialias|QFont::PreferQuality));f.setHintingPreference(QFont::PreferFullHinting);root->setFont(f);
#endif
   auto g=QGuiApplication::primaryScreen()->availableGeometry();root->setMinimumSize(std::min(880,g.width()-24),std::min(600,g.height()-24));root->resize(std::min(1080,g.width()-48),std::min(740,g.height()-48));connectWidgets();if(auto*nav=qobject_cast<QListWidget*>(widget("nav"))){nav->setItemDelegate(new OriginalNavigationDelegate(nav));nav->setMouseTracking(true);}if(auto*links=qobject_cast<QListWidget*>(widget("link_list")))links->setItemDelegate(new OriginalShortcutDelegate(links));return true;
  }
  void section(int index){if(!root)return;auto*stack=qobject_cast<QStackedWidget*>(widget("stack"));auto*nav=qobject_cast<QListWidget*>(widget("nav"));int parent=index==5||index==7?2:index==6?0:index;QList<int> routes{0,1,2,3,4,8,9};if(nav){QSignalBlocker b(nav);nav->setCurrentRow(std::max(0,int(routes.indexOf(parent))));}if(stack)stack->setCurrentIndex(index);root->show();root->raise();root->activateWindow();}
  QJsonValue get(QWidget*w,const QString&property){if(!w)return QJsonValue();if(property=="data"){if(auto*c=qobject_cast<QComboBox*>(w))return QJsonValue::fromVariant(c->currentData());}if(property=="date")return w->property("dateISO").toString();if(auto*n=number(w);n&&w->property("originalClass")=="Stepper")return n->value_;if(auto*n=dynamic_cast<OriginalNumber*>(w))return n->value_;if(auto*c=qobject_cast<QComboBox*>(w))return c->currentIndex();if(auto*b=qobject_cast<QAbstractButton*>(w))return b->isCheckable()?QJsonValue(b->isChecked()):QJsonValue(b->text());if(auto*l=qobject_cast<QLineEdit*>(w))return l->text();if(auto*p=qobject_cast<QPlainTextEdit*>(w))return p->toPlainText();if(auto*l=qobject_cast<QListWidget*>(w))return l->currentRow();if(auto*s=qobject_cast<QSlider*>(w))return s->value();return QJsonValue::fromVariant(w->property(property.toUtf8()));}
  void set(QWidget*w,const QJsonValue&value){if(!w)return;QSignalBlocker blocker(w);if(auto*t=dynamic_cast<OriginalToggle*>(w);t&&value.isBool()){t->syncChecked(value.toBool());return;}if(w->property("originalClass")=="Stepper"){if(auto*n=number(w)){QSignalBlocker b(n);n->setNumber(value.toDouble());}return;}if(auto*n=dynamic_cast<OriginalNumber*>(w)){n->setNumber(value.toDouble());return;}if(auto*c=qobject_cast<QComboBox*>(w)){int at=value.isDouble()?value.toInt():c->findData(value.toVariant());if(at<0&&value.isString())at=c->findText(value.toString());c->setCurrentIndex(std::max(0,at));return;}if(auto*b=qobject_cast<QAbstractButton*>(w)){if(value.isBool())b->setChecked(value.toBool());else b->setText(value.toString());return;}if(auto*l=qobject_cast<QLineEdit*>(w)){if(l->text()!=value.toString())l->setText(value.toString());return;}if(auto*p=qobject_cast<QPlainTextEdit*>(w)){if(p->toPlainText()!=value.toString())p->setPlainText(value.toString());return;}if(auto*l=qobject_cast<QLabel*>(w)){l->setText(value.toString());return;}if(auto*l=qobject_cast<QListWidget*>(w)){l->setCurrentRow(value.toInt(-1));return;}if(auto*s=qobject_cast<QSlider*>(w)){s->setValue(value.toInt());return;}if(auto*t=qobject_cast<QTabWidget*>(w)){t->setCurrentIndex(value.toInt());return;}if(auto*p=qobject_cast<QProgressBar*>(w))p->setValue(value.toInt());}
  QJsonValue op(const QJsonObject&r){QString op=r.value("op").toString(),name=r.value("name").toString();if(op=="open"){if(!root&&!load(r.value("directory").toString()))return false;section(r.value("section").toInt());return true;}if(op=="batch"){for(const auto&v:r.value("items").toArray())op_apply(v.toObject());return true;}return op_apply(r);}
  QJsonValue op_apply(const QJsonObject&r){QString op=r.value("op").toString();auto*w=widget(r.value("name").toString());
   if(op=="exerciseSelect"){auto*select=dynamic_cast<OriginalSelect*>(w);if(!select||select->count()<2)return false;select->showPopup();QPointer<OriginalSelect> target=select;int index=r.value("index").toInt();QString capture=r.value("capture").toString();QTimer::singleShot(70,select,[target,index,capture](){if(!target||!target->options())return;auto*view=target->options();auto at=view->model()->index(index,0);view->scrollTo(at);auto position=view->visualRect(at).center();if(!capture.isEmpty())view->window()->grab().save(capture);QPointF global=view->viewport()->mapToGlobal(position);QMouseEvent down(QEvent::MouseButtonPress,QPointF(position),global,Qt::LeftButton,Qt::LeftButton,Qt::NoModifier);QMouseEvent up(QEvent::MouseButtonRelease,QPointF(position),global,Qt::LeftButton,Qt::NoButton,Qt::NoModifier);QApplication::sendEvent(view->viewport(),&down);QApplication::sendEvent(view->viewport(),&up);});return true;}
   if(op=="exerciseScroll"){auto*scroll=dynamic_cast<OriginalScrollArea*>(w);if(!scroll||!dynamic_cast<OriginalScrollBar*>(scroll->verticalScrollBar())||scroll->verticalScrollBar()->maximum()<=0)return false;scroll->verticalScrollBar()->setValue(0);auto point=scroll->viewport()->rect().center();QWheelEvent wheel(QPointF(point),QPointF(scroll->viewport()->mapToGlobal(point)),QPoint(),QPoint(0,-120),Qt::NoButton,Qt::NoModifier,Qt::NoScrollPhase,false);QApplication::sendEvent(scroll->viewport(),&wheel);return true;}
   if(op=="scrollValue"){auto*scroll=qobject_cast<QAbstractScrollArea*>(w);return scroll?QJsonValue(scroll->verticalScrollBar()->value()):QJsonValue();}
if(op=="autostartEnabled"){
#ifdef Q_OS_WIN
 QSettings settings("HKEY_CURRENT_USER\\Software\\Microsoft\\Windows\\CurrentVersion\\Run",QSettings::NativeFormat);return !settings.value("HanroroDesktop").toString().isEmpty();
#else
 return false;
#endif
}if(op=="appPicker"){if(originalApps){originalApps->raise();return true;}originalApps=new OriginalApps(root);originalApps->show();return true;}if(op=="appRows"){if(originalApps)originalApps->populate(r.value("items").toArray());return true;}if(op=="edit"&&w){auto value=r.value("value");if(auto*b=qobject_cast<QAbstractButton*>(w)){if(r.value("click").toBool())b->click();else b->setChecked(value.toBool());}else if(auto*p=qobject_cast<QPlainTextEdit*>(w))p->setPlainText(value.toString());else if(auto*l=qobject_cast<QLineEdit*>(w))l->setText(value.toString());else if(auto*c=qobject_cast<QComboBox*>(w))c->setCurrentIndex(value.toInt());else if(auto*s=qobject_cast<QSlider*>(w))s->setValue(value.toInt());return true;}if(op=="later"){auto name=r.value("method").toString();auto args=r.value("args").toArray();QTimer::singleShot(r.value("delay").toInt(150),[name,args](){originalPost(name,args);});return true;}if(op=="isOpen")return root&&root->isVisible();if(op=="picker"){originalPicker(r,root);return true;}if(op=="palette"){originalPalette(r,root);return true;}if(op=="confirm"){QPointer<QDialog> parent=root;QTimer::singleShot(0,[parent,r](){if(QMessageBox::question(parent,r.value("title").toString(),r.value("text").toString())==QMessageBox::Yes)originalPost("fileReply",QJsonArray{r.value("kind"),r.value("paths"),r.value("context")});});return true;}if(op=="imageSize"){QImageReader reader(r.value("path").toString());auto s=reader.size();return QJsonArray{s.width(),s.height()};}if(op=="screens"){QJsonArray screens;for(auto*s:QGuiApplication::screens())screens.append(QJsonObject{{"text",s->name()},{"data",s->name()}});return screens;}if(op=="resize"&&root){root->resize(r.value("width").toInt(),r.value("height").toInt());return true;}if(op=="capture"&&root){QString path=r.value("path").toString();QPointer<QDialog> target=root;QTimer::singleShot(400,[path,target](){if(target)target->grab().save(path);QCoreApplication::quit();});return true;}if(op=="property"&&w){w->setProperty(r.value("property").toString().toUtf8(),r.value("value").toVariant());return true;}if(op=="get")return get(w,r.value("property").toString());if(op=="set"){if(auto*s=qobject_cast<QStackedWidget*>(w)){s->setCurrentIndex(r.value("value").toInt());return true;}set(w,r.value("value"));return true;}if(op=="enabled"&&w){w->setEnabled(r.value("value").toBool());return true;}if(op=="visible"&&w){w->setVisible(r.value("value").toBool());return true;}if(op=="section"){section(r.value("value").toInt());return true;}if(op=="close"&&root){root->hide();return true;}
   if(op=="list"){if(auto*l=qobject_cast<QListWidget*>(w)){QSignalBlocker b(l);auto rows=r.value("items").toArray();QString key=QString::fromUtf8(QJsonDocument(rows).toJson(QJsonDocument::Compact));if(l->property("itemsKey").toString()!=key){int selected=l->currentRow();l->clear();for(const auto&v:rows){auto row=v.isString()?QJsonObject{{"text",v}}:v.toObject();auto*item=new QListWidgetItem(row.value("text").toString());item->setData(Qt::UserRole,row.value("data").toVariant());item->setToolTip(row.value("tooltip").toString());QString icon=row.value("icon").toString();if(!icon.isEmpty())item->setIcon(QIcon(icon));l->addItem(item);if(r.value("name").toString()=="wallpaper_list"){
 int index=l->count()-1;item->setSizeHint(QSize(200,64));auto*entry=new QWidget;auto*h=new QHBoxLayout(entry);h->setContentsMargins(10,4,10,4);auto*image=new QLabel;image->setFixedSize(52,52);image->setPixmap(QIcon(row.value("path").toString()).pixmap(48,48));h->addWidget(image);auto*label=new QLabel(row.value("text").toString());label->setToolTip(row.value("path").toString());h->addWidget(label,1);auto*stepper=new QWidget;auto*layout=new QHBoxLayout(stepper);layout->setContentsMargins(0,0,0,0);layout->setSpacing(3);auto*minus=new OriginalAnimatedButton;minus->setText("−");auto*n=new OriginalNumber;n->configure(QJsonObject{{"_min",1},{"_max",86400},{"_step",1},{"_decimals",0},{"_value",row.value("seconds")}});auto*plus=new OriginalAnimatedButton;plus->setText("+");minus->setFixedSize(36,38);plus->setFixedSize(36,38);layout->addWidget(minus);layout->addWidget(n);layout->addWidget(plus);n->onValue=[index](double value){originalPost("settingsWallpaperDuration",QJsonArray{index,value});};QObject::connect(minus,&QPushButton::clicked,n,[n](){n->step(-1);});QObject::connect(plus,&QPushButton::clicked,n,[n](){n->step(1);});h->addWidget(stepper);h->addWidget(new QLabel("초"));l->setItemWidget(item,entry);
 }}l->setProperty("itemsKey",key);l->setCurrentRow(std::min(selected,l->count()-1));}if(r.contains("select"))l->setCurrentRow(r.value("select").toInt(-1));return true;}}
   if(op=="combo"){if(auto*c=qobject_cast<QComboBox*>(w)){QSignalBlocker b(c);auto rows=r.value("items").toArray();QString key=QString::fromUtf8(QJsonDocument(rows).toJson(QJsonDocument::Compact));if(c->property("itemsKey").toString()!=key){c->clear();for(const auto&v:rows){auto row=v.toObject();c->addItem(row.value("text").toString(),row.value("data").toVariant());}c->setProperty("itemsKey",key);}int i=c->findData(r.value("selected").toVariant());c->setCurrentIndex(std::max(0,i));return true;}}
   if(op=="image"){if(auto*l=qobject_cast<QLabel*>(w)){QString path=r.value("path").toString();QUrl u(path);if(u.isLocalFile())path=u.toLocalFile();if(l->property("imagePath").toString()!=path){QPixmap pix(path);if(r.contains("width")&&!pix.isNull())pix=pix.scaled(r.value("width").toInt(),r.value("height").toInt(),Qt::KeepAspectRatio,Qt::SmoothTransformation);l->setPixmap(pix);l->setProperty("imagePath",path);}return true;}}
   if(op=="style"&&root){root->setProperty("darkTheme",r.value("dark").toBool());QString css=r.value("value").toString();if(root->styleSheet()!=css)root->setStyleSheet(css);return true;}
   if(op=="filter"){if(auto*l=qobject_cast<QListWidget*>(w)){QString search=r.value("value").toString();for(int i=0;i<l->count();++i)l->item(i)->setHidden(!l->item(i)->text().contains(search,Qt::CaseInsensitive));return true;}}
   return QJsonValue();
  }
 };
 static OriginalSettings originalSettings;
