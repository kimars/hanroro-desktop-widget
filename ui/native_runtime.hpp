#pragma once
#include <QtQuick/QQuickWindow>
#include "native_pet.hpp"
#include "native_desktop.hpp"
static QQuickWindow* originalWindow(){for(auto*w:QGuiApplication::allWindows())if(w->objectName()=="originalRoot")return qobject_cast<QQuickWindow*>(w);return nullptr;}
static QMediaPlayer* originalAlarm=nullptr;
static QPointer<QSystemTrayIcon> originalTray;
static QPointer<QMenu> originalTrayMenu;
static QJsonValue originalRuntime(const QJsonObject&r){
 auto*w=originalWindow();QString op=r.value("op").toString();
 if(op=="cleanup"){for(auto*b:QGuiApplication::allWindows())if(b->objectName()=="originalBackground"){b->hide();originalDetachChild(b);}if(originalPet)delete originalPet;if(originalTray)delete originalTray;if(originalTrayMenu)delete originalTrayMenu;if(originalSettings.root)delete originalSettings.root;return true;}
 if(op=="tray"){
  QApplication::setQuitOnLastWindowClosed(false);if(!r.value("enabled").toBool()||!QSystemTrayIcon::isSystemTrayAvailable())return false;
  originalTray=new QSystemTrayIcon(QIcon(r.value("assets").toString()+"/icon.ico"),qApp);originalTray->setToolTip("한로로 바탕화면 위젯 · "+r.value("version").toString());originalTrayMenu=new QMenu;
  for(auto row:QList<QPair<QString,QString>>{{"설정","settings"},{"업데이트 확인","trayUpdates"},{"배치 편집","toggleEdit"},{"바탕화면에 적용","desktopMode"},{"미리보기","previewMode"},{"",""},{"애니메이션 일시 정지","toggleBackground"},{"종료","quit"}}){if(row.first.isEmpty()){originalTrayMenu->addSeparator();continue;}auto*a=originalTrayMenu->addAction(row.first);QObject::connect(a,&QAction::triggered,a,[row](){originalPost(row.second,{});});}originalTray->setContextMenu(originalTrayMenu);QObject::connect(originalTray,&QSystemTrayIcon::activated,originalTray,[](QSystemTrayIcon::ActivationReason reason){if(reason==QSystemTrayIcon::Trigger||reason==QSystemTrayIcon::DoubleClick)originalPost("settings",{});});originalTray->show();return true;
 }
 if(op=="pet")return originalPetUpdate(r);
 if(op=="modal")return QApplication::activeModalWidget()!=nullptr;
 if(op=="quit"){QTimer::singleShot(0,[](){QCoreApplication::quit();});return true;}
 if(op=="alarm"){if(!originalAlarm){originalAlarm=new QMediaPlayer(qApp);auto*audio=new QAudioOutput(originalAlarm);originalAlarm->setAudioOutput(audio);}originalAlarm->stop();QString path=r.value("path").toString();if(path.isEmpty()){QApplication::beep();return true;}originalAlarm->audioOutput()->setVolume(r.value("volume").toDouble(.65));originalAlarm->setLoops(QMediaPlayer::Infinite);originalAlarm->setSource(QUrl::fromLocalFile(path));originalAlarm->play();return true;}
 if(op=="stopAlarm"){if(originalAlarm)originalAlarm->stop();return true;}
 if(op=="launch"){QString path=r.value("target").toString();return QDesktopServices::openUrl(QFileInfo::exists(path)?QUrl::fromLocalFile(path):QUrl(path));}
 if(op=="screens"){QJsonArray rows;for(auto*s:QGuiApplication::screens()){auto g=s->availableGeometry(),full=s->geometry();rows.append(QJsonObject{{"name",s->name()},{"x",g.x()},{"y",g.y()},{"width",g.width()},{"height",g.height()},{"fullX",full.x()},{"fullY",full.y()},{"fullWidth",full.width()},{"fullHeight",full.height()},{"dpr",s->devicePixelRatio()}});}return rows;}
 if(!w)return QJsonValue();
 if(op=="attachBackground"){for(auto*b:QGuiApplication::allWindows())if(b->objectName()=="originalBackground"&&b->isVisible())return originalAttachChild(b);return false;}
 if(op=="desktop"){
  bool desktop=r.value("enabled").toBool();auto screens=QGuiApplication::screens();auto*s=QGuiApplication::primaryScreen();for(auto*screen:screens)if(screen->name()==r.value("screen").toString())s=screen;
  for(auto*b:QGuiApplication::allWindows())if(b->objectName()=="originalBackground"){b->hide();originalDetachChild(b);}
  w->hide();w->setFlags(desktop?Qt::Tool|Qt::FramelessWindowHint:Qt::Window);w->setProperty("desktopActive",desktop);w->setScreen(s);w->setColor(desktop?QColor(Qt::transparent):QColor("#e6e7e5"));
  w->setMask(desktop?QRegion(0,0,1,1):QRegion());if(desktop)w->setGeometry(s->availableGeometry());else{w->resize(1440,810);w->setPosition(s->availableGeometry().center()-QPoint(720,405));}w->show();return QString::number(qulonglong(w->winId()));
 }
 if(op=="regions"){if(w->property("desktopActive").toBool()){QRegion mask;for(auto v:r.value("regions").toArray()){auto row=v.toObject();mask+=QRect(row.value("x").toInt(),row.value("y").toInt(),row.value("w").toInt(),row.value("h").toInt());}w->setMask(mask.isEmpty()?QRegion(0,0,1,1):mask);}return true;}
 if(op=="input"){if(r.value("enabled").toBool())w->requestActivate();return true;}
 if(op=="rootInfo"){auto*s=w->screen();auto g=s->geometry();QJsonObject result{{"hwnd",QString::number(qulonglong(w->winId()))},{"screen",s->name()},{"width",g.width()*s->devicePixelRatio()},{"height",g.height()*s->devicePixelRatio()}};for(auto*b:QGuiApplication::allWindows())if(b->objectName()=="originalBackground"){result.insert("background",QString::number(qulonglong(b->winId())));auto p=b->position();result.insert("x",p.x());result.insert("y",p.y());}return result;}
 return QJsonValue();
}
