#pragma once
// Asynchronous Qt dialogs preserve the existing UI without holding a Rust QObject borrow.
static void originalPicker(const QJsonObject&r,QWidget*parent){
 QPointer<QWidget> p(parent);QTimer::singleShot(0,[r,p](){QStringList paths;QString title=r.value("title").toString("파일 선택"),filter=r.value("filter").toString("모든 파일 (*)");
  if(r.value("folder").toBool()){auto value=QFileDialog::getExistingDirectory(p,title);if(!value.isEmpty())paths<<value;}
  else if(r.value("save").toBool()){auto value=QFileDialog::getSaveFileName(p,title,{},filter);if(!value.isEmpty())paths<<value;}
  else if(r.value("multiple").toBool())paths=QFileDialog::getOpenFileNames(p,title,{},filter);
  else{auto value=QFileDialog::getOpenFileName(p,title,{},filter);if(!value.isEmpty())paths<<value;}
  if(!paths.isEmpty())originalPost("fileReply",QJsonArray{r.value("kind"),QJsonArray::fromStringList(paths),r.value("context")});
 });
}
static void originalDate(QWidget*source,const QString&assets){
 QPointer<QPushButton> button=qobject_cast<QPushButton*>(source);if(!button)return;auto*d=new QDialog(button->window());d->setAttribute(Qt::WA_DeleteOnClose);d->setWindowModality(Qt::ApplicationModal);d->setWindowTitle("날짜 선택");d->resize(330,340);d->setStyleSheet(button->window()->styleSheet());
 auto selected=std::make_shared<QDate>(QDate::fromString(button->property("dateISO").toString(),Qt::ISODate));if(!selected->isValid())*selected=QDate::currentDate();auto month=std::make_shared<QDate>(selected->year(),selected->month(),1);
 auto*v=new QVBoxLayout(d);v->setContentsMargins(18,18,18,18);v->setSpacing(12);auto*header=new QHBoxLayout;auto*prev=new QToolButton;prev->setProperty("legacyName","calendarNav");prev->setFixedSize(28,28);prev->setIcon(QIcon(assets+"/icons/dark/chevron-left.svg"));header->addWidget(prev);auto*title=new QLabel;title->setAlignment(Qt::AlignCenter);title->setStyleSheet("font-size:17px;font-weight:650;");header->addWidget(title,1);auto*next=new QToolButton;next->setProperty("legacyName","calendarNav");next->setFixedSize(28,28);next->setIcon(QIcon(assets+"/icons/dark/chevron-right.svg"));header->addWidget(next);v->addLayout(header);
 auto*grid=new QGridLayout;grid->setSpacing(4);QStringList days{"일","월","화","수","목","금","토"};for(int col=0;col<7;++col){auto*l=new QLabel(days[col]);l->setAlignment(Qt::AlignCenter);l->setStyleSheet("color:#7a8a8c;font-weight:600;");grid->addWidget(l,0,col);}auto buttons=std::make_shared<QList<QPushButton*>>();for(int i=0;i<42;++i){auto*b=new QPushButton;b->setProperty("legacyName","day");b->setFixedSize(38,32);grid->addWidget(b,1+i/7,i%7);buttons->append(b);QObject::connect(b,&QPushButton::clicked,d,[d,month,selected,i](){int day=i-month->dayOfWeek()%7+1;if(day>0&&day<=month->daysInMonth()){*selected=QDate(month->year(),month->month(),day);d->accept();}});}v->addLayout(grid);
 auto*foot=new QHBoxLayout;auto*today=new QPushButton("오늘");foot->addWidget(today);foot->addStretch();auto*cancel=new QPushButton("취소");foot->addWidget(cancel);v->addLayout(foot);
 auto refresh=[month,selected,buttons,title](){title->setText(QString::number(month->year())+"년 "+QString::number(month->month())+"월");int first=month->dayOfWeek()%7;for(int i=0;i<buttons->size();++i){auto*b=buttons->at(i);int day=i-first+1;bool valid=day>=1&&day<=month->daysInMonth();b->setVisible(valid);if(valid){b->setText(QString::number(day));b->setProperty("selected",QDate(month->year(),month->month(),day)==*selected);b->style()->unpolish(b);b->style()->polish(b);}}};
 QObject::connect(prev,&QToolButton::clicked,d,[month,refresh](){*month=month->addMonths(-1);refresh();});QObject::connect(next,&QToolButton::clicked,d,[month,refresh](){*month=month->addMonths(1);refresh();});QObject::connect(today,&QPushButton::clicked,d,[d,selected](){*selected=QDate::currentDate();d->accept();});QObject::connect(cancel,&QPushButton::clicked,d,&QDialog::reject);QObject::connect(d,&QDialog::accepted,d,[button,selected](){if(button){button->setProperty("dateISO",selected->toString(Qt::ISODate));button->setText(selected->toString("yyyy.MM.dd"));}});refresh();d->show();
}
class OriginalColorPlane:public QWidget {
public:
 int hue_=0;double sat_=0.,val_=1.;std::function<void(QColor)> changed;
 explicit OriginalColorPlane(const QColor&color,QWidget*p=nullptr):QWidget(p){setMinimumSize(250,160);setFocusPolicy(Qt::StrongFocus);setCursor(Qt::CrossCursor);setColor(color);}
 QColor color()const{return QColor::fromHsvF(hue_/359.,sat_,val_);}
 void notify(){update();if(changed)changed(color());}
 void setColor(const QColor&c){hue_=std::max(0,c.hsvHue());sat_=c.hsvSaturationF();val_=c.valueF();notify();}
 void setHue(int v){hue_=v;notify();}
 void paintEvent(QPaintEvent*)override{QPainter p(this);p.setRenderHint(QPainter::Antialiasing);QRectF r=QRectF(rect()).adjusted(1,1,-1,-1);QPainterPath clip;clip.addRoundedRect(r,8,8);p.setClipPath(clip);p.fillRect(r,QColor::fromHsv(hue_,255,255));QLinearGradient white(r.left(),0,r.right(),0);white.setColorAt(0,Qt::white);white.setColorAt(1,QColor(255,255,255,0));p.fillRect(r,white);QLinearGradient black(0,r.top(),0,r.bottom());black.setColorAt(0,QColor(0,0,0,0));black.setColorAt(1,Qt::black);p.fillRect(r,black);double x=r.left()+r.width()*sat_,y=r.top()+r.height()*(1-val_);p.setClipping(false);p.setBrush(Qt::NoBrush);p.setPen(QPen(QColor("#ffffff"),2));p.drawEllipse(QRectF(x-5,y-5,10,10));p.setPen(QPen(QColor("#344742"),1));p.drawEllipse(QRectF(x-6,y-6,12,12));}
 void pick(const QPointF&p){sat_=std::clamp((p.x()-1)/std::max(1,width()-2),0.,1.);val_=1-std::clamp((p.y()-1)/std::max(1,height()-2),0.,1.);notify();}
 void mousePressEvent(QMouseEvent*e)override{if(e->button()==Qt::LeftButton){setFocus();pick(e->position());}}
 void mouseMoveEvent(QMouseEvent*e)override{if(e->buttons()&Qt::LeftButton)pick(e->position());}
 void keyPressEvent(QKeyEvent*e)override{switch(e->key()){case Qt::Key_Left:sat_=std::max(0.,sat_-.01);break;case Qt::Key_Right:sat_=std::min(1.,sat_+.01);break;case Qt::Key_Up:val_=std::min(1.,val_+.01);break;case Qt::Key_Down:val_=std::max(0.,val_-.01);break;default:QWidget::keyPressEvent(e);return;}notify();}
};
class OriginalHueWheel:public QWidget {
public:
 int hue_=0;std::function<void(int)> changed;
 explicit OriginalHueWheel(int hue,QWidget*p=nullptr):QWidget(p),hue_(hue){setFixedHeight(126);setCursor(Qt::CrossCursor);setFocusPolicy(Qt::StrongFocus);}
 void notify(){update();if(changed)changed(hue_);}
 void paintEvent(QPaintEvent*)override{QPainter p(this);p.setRenderHint(QPainter::Antialiasing);auto c=rect().center();QConicalGradient g(c,0);for(int i=0;i<13;++i)g.setColorAt(i/12.,QColor::fromHsv(qRound(i/12.*359),255,255));p.setPen(QPen(g,22));p.setBrush(Qt::NoBrush);p.drawEllipse(c,48,48);double a=hue_/359.*6.283185307179586;p.setPen(QPen(Qt::white,3));p.drawEllipse(QRectF(c.x()+48*std::cos(a)-7,c.y()-48*std::sin(a)-7,14,14));}
 void pick(const QPointF&p){auto c=rect().center();double turns=std::atan2(c.y()-p.y(),p.x()-c.x())/6.283185307179586;hue_=qRound((turns-std::floor(turns))*359);notify();}
 void mousePressEvent(QMouseEvent*e)override{if(e->button()==Qt::LeftButton)pick(e->position());}
 void mouseMoveEvent(QMouseEvent*e)override{if(e->buttons()&Qt::LeftButton)pick(e->position());}
 void keyPressEvent(QKeyEvent*e)override{if(e->key()==Qt::Key_Left||e->key()==Qt::Key_Right){hue_=(hue_+(e->key()==Qt::Key_Right?1:-1)+360)%360;notify();}else QWidget::keyPressEvent(e);}
};
static void originalPalette(const QJsonObject&r,QWidget*parent){
 auto*d=new QDialog(parent);d->setAttribute(Qt::WA_DeleteOnClose);d->setWindowModality(Qt::ApplicationModal);d->setWindowTitle(r.value("title").toString("색상 선택"));if(parent)d->setStyleSheet(parent->styleSheet());d->setFixedSize(370,540);QColor color(r.value("value").toString("#f2f7fb"));if(!color.isValid())color=QColor("#f2f7fb");auto selected=std::make_shared<QColor>(color);
 auto*v=new QVBoxLayout(d);v->setContentsMargins(22,22,22,22);v->setSpacing(14);auto*title=new QLabel(d->windowTitle());title->setProperty("legacyName","cardTitle");v->addWidget(title);auto*grid=new QGridLayout;grid->setSpacing(7);auto*plane=new OriginalColorPlane(color);auto*hue=new OriginalHueWheel(std::max(0,color.hsvHue()));
 QStringList values{"#f2f7fb","#e1ece5","#dce9fa","#d8ece7","#fae2e5","#f8eaca","#ffffff","#c2b0e1","#95acd7","#89b7ad","#d3a3b4","#d2bd90","#263543","#39334c","#242436","#4f4370","#705d82","#a086d7"};for(int i=0;i<values.size();++i){auto*b=new QPushButton;b->setFixedSize(42,27);auto value=values[i];b->setStyleSheet("background:"+value+";border:1px solid #d2dfd7;border-radius:7px;");QObject::connect(b,&QPushButton::clicked,d,[value,plane,hue](){QColor c(value);hue->hue_=std::max(0,c.hsvHue());hue->update();plane->setColor(c);});grid->addWidget(b,i/6,i%6);}v->addLayout(grid);auto*field=new QHBoxLayout;field->setSpacing(12);field->addWidget(plane,1);v->addWidget(hue);v->addLayout(field,1);auto*preview=new QFrame;preview->setFixedHeight(25);v->addWidget(preview);
 auto update=[preview,selected](QColor c){*selected=c;preview->setStyleSheet("background:"+c.name()+";border:1px solid #b6c9bd;border-radius:7px;");};plane->changed=update;hue->changed=[plane](int value){plane->setHue(value);};update(color);
 auto*foot=new QHBoxLayout;auto*cancel=new QPushButton("취소");auto*ok=new QPushButton("선택");ok->setProperty("legacyName","primary");foot->addStretch();foot->addWidget(cancel);foot->addWidget(ok);v->addLayout(foot);QObject::connect(cancel,&QPushButton::clicked,d,&QDialog::reject);QObject::connect(ok,&QPushButton::clicked,d,&QDialog::accept);QObject::connect(d,&QDialog::accepted,d,[r,selected](){originalPost("settingsColor",QJsonArray{r.value("kind"),r.value("context"),selected->name()});});d->show();
}
