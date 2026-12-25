#pragma once
#include <QtQuick/QQuickWindow>
#include <QtQuick/QQuickItem>
#include <QtQml/QQmlComponent>
#include <QtQml/QQmlEngine>
#include <QtQml/QQmlContext>
#include "native_pet.hpp"
#include "native_desktop.hpp"
static QQuickWindow* originalWindow(){for(auto*w:QGuiApplication::allWindows())if(w->objectName()=="originalRoot")return qobject_cast<QQuickWindow*>(w);return nullptr;}
static QQuickItem* originalVisibleNotice(QQuickItem*root){if(!root)return nullptr;if(root->objectName()=="updateAnnouncement"&&root->isVisible())return root;for(auto*child:root->childItems())if(auto*notice=originalVisibleNotice(child))return notice;return nullptr;}
static QMediaPlayer* originalAlarm=nullptr;
static QPointer<QQuickWindow> originalTransition;
static void originalRetireTransition(){
 // A transition can finish from a QML animation signal. Never destroy its
 // executing object synchronously, and release the active pointer immediately.
 auto previous=originalTransition;
 originalTransition=nullptr;
 if(previous){previous->hide();originalDetachChild(previous);previous->deleteLater();}
}
static QString originalLogPath;
static QMutex originalLogMutex;
static void originalQtMessage(QtMsgType type,const QMessageLogContext&,const QString&message){if(type==QtDebugMsg)return;QMutexLocker lock(&originalLogMutex);QFile file(originalLogPath);if(file.open(QIODevice::WriteOnly|QIODevice::Append)){QByteArray line=QDateTime::currentDateTime().toString(Qt::ISODate).toUtf8()+" Qt "+message.toUtf8()+"\n";file.write(line);file.flush();}}
#include "native_crash.hpp"
static QPointer<QSystemTrayIcon> originalTray;
static QPointer<QMenu> originalTrayMenu;
static QString originalNotifiedUpdate;
static QJsonValue originalRuntime(const QJsonObject&r){
 auto*w=originalWindow();QString op=r.value("op").toString();
 if(op=="cleanup"){if(originalTransition){originalTransition->hide();originalDetachChild(originalTransition);delete originalTransition;}for(auto*b:QGuiApplication::allWindows())if(b->objectName()=="originalBackground"){b->hide();originalDetachChild(b);}if(originalPet)delete originalPet;if(originalTray)delete originalTray;if(originalTrayMenu)delete originalTrayMenu;if(originalSettings.root)delete originalSettings.root;if(originalAlarm){originalAlarm->stop();delete originalAlarm;originalAlarm=nullptr;}QList<QPointer<QWindow>> roots;for(auto*window:QGuiApplication::allWindows())if(window->objectName()=="originalRoot"||window->objectName()=="originalBackground")roots.append(window);for(auto window:roots)if(window)delete window;QCoreApplication::sendPostedEvents(nullptr,QEvent::DeferredDelete);return true;}
 if(op=="tray"){
  QApplication::setQuitOnLastWindowClosed(false);if(!r.value("enabled").toBool()||!QSystemTrayIcon::isSystemTrayAvailable())return false;
  originalTray=new QSystemTrayIcon(QIcon(r.value("assets").toString()+"/icon.ico"),qApp);originalTray->setToolTip("한로로 바탕화면 위젯 · "+r.value("version").toString());originalTrayMenu=new QMenu;
  for(auto row:QList<QPair<QString,QString>>{{"설정","settings"},{"업데이트 확인","trayUpdates"},{"배치 편집","toggleEdit"},{"바탕화면에 적용","desktopMode"},{"미리보기","previewMode"},{"",""},{"애니메이션 일시 정지","toggleBackground"},{"종료","quit"}}){if(row.first.isEmpty()){originalTrayMenu->addSeparator();continue;}auto*a=originalTrayMenu->addAction(row.first);QObject::connect(a,&QAction::triggered,a,[row](){originalPost(row.second,{});});}QObject::connect(originalTray,&QSystemTrayIcon::messageClicked,originalTray,[](){originalPost("trayUpdates",{});});originalTray->setContextMenu(originalTrayMenu);QObject::connect(originalTray,&QSystemTrayIcon::activated,originalTray,[](QSystemTrayIcon::ActivationReason reason){if(reason==QSystemTrayIcon::Trigger||reason==QSystemTrayIcon::DoubleClick)originalPost("settings",{});});originalTray->show();return true;
 }
 if(op=="updateToast"){QString version=r.value("version").toString();if(!originalTray||!originalTray->isVisible()||version.isEmpty())return false;if(originalNotifiedUpdate==version)return true;originalNotifiedUpdate=version;originalTray->showMessage("한로로 위젯 업데이트",version+" 버전을 사용할 수 있습니다."+(r.value("autoInstall").toBool()?" 자동 설치를 준비합니다.":" 눌러서 업데이트를 확인하세요."),QSystemTrayIcon::Information,12000);return true;}
 if(op=="noticeTest"&&w){w->setProperty("desktopActive",true);QString path=r.value("path").toString();QPointer<QQuickWindow> target=w;QTimer::singleShot(600,w,[target,path](){if(target)target->grabWindow().save(path);});auto*notice=originalVisibleNotice(w->contentItem());return notice&&notice->isVisible();}
 if(op=="noticeVisible"&&w){auto*notice=originalVisibleNotice(w->contentItem());return notice&&notice->isVisible()&&notice->opacity()>.9;}
 if(op=="noticeTestEnd"&&w){w->setProperty("desktopActive",false);return true;}
 if(op=="pet")return originalPetUpdate(r);
 if(op=="modal"){auto*focus=QApplication::focusWidget();return QApplication::activeModalWidget()!=nullptr||qobject_cast<QLineEdit*>(focus)||qobject_cast<QPlainTextEdit*>(focus)||qobject_cast<QTextEdit*>(focus);}
 if(op=="quit"){QTimer::singleShot(0,[](){QCoreApplication::quit();});return true;}
 if(op=="alarm"){if(!originalAlarm){originalAlarm=new QMediaPlayer(qApp);auto*audio=new QAudioOutput(originalAlarm);originalAlarm->setAudioOutput(audio);}originalAlarm->stop();QString path=r.value("path").toString();if(path.isEmpty()){QApplication::beep();return true;}originalAlarm->audioOutput()->setVolume(r.value("volume").toDouble(.65));originalAlarm->setLoops(QMediaPlayer::Infinite);originalAlarm->setSource(QUrl::fromLocalFile(path));originalAlarm->play();return true;}
 if(op=="stopAlarm"){if(originalAlarm)originalAlarm->stop();return true;}
 if(op=="appWindow")return originalToggleApp(r.value("target").toString());
 if(op=="launch"){QString path=r.value("target").toString();return QDesktopServices::openUrl(QFileInfo::exists(path)?QUrl::fromLocalFile(path):QUrl(path));}
 if(op=="screens"){QJsonArray rows;for(auto*s:QGuiApplication::screens()){auto g=s->availableGeometry(),full=s->geometry();rows.append(QJsonObject{{"name",s->name()},{"x",g.x()},{"y",g.y()},{"width",g.width()},{"height",g.height()},{"fullX",full.x()},{"fullY",full.y()},{"fullWidth",full.width()},{"fullHeight",full.height()},{"dpr",s->devicePixelRatio()}});}return rows;}
 if(op=="logging"){originalLogPath=r.value("directory").toString()+"/app.log";originalInstallCrashLog(originalLogPath+".crash.log");qInstallMessageHandler(originalQtMessage);return true;}
 if(!w)return QJsonValue();
 if(op=="transitionClose"){originalRetireTransition();return true;}
 if(op=="transitionCreate"){
  originalRetireTransition();
  auto*engine=qmlEngine(w);if(!engine)return false;QQmlComponent component(engine,QUrl::fromLocalFile(r.value("directory").toString()+"/qml/PhotoTransitionWindow.qml"));
  auto*object=component.createWithInitialProperties(QVariantMap{{"transitionGeneration",r.value("generation").toInt()},{"previousSource",QUrl(r.value("previous").toString())},{"nextSource",QUrl(r.value("previous").toString())},{"duration",r.value("duration").toInt(800)}},qmlContext(w));originalTransition=qobject_cast<QQuickWindow*>(object);if(!originalTransition){delete object;return false;}QQmlEngine::setObjectOwnership(object,QQmlEngine::CppOwnership);object->setParent(qApp);originalTransition->setScreen(w->screen());originalTransition->setGeometry(w->screen()->geometry());return true;
 }
 if(op=="transitionShow"){if(!originalTransition||!originalAttachChild(originalTransition))return false;QPointer<QQuickWindow> target=originalTransition;QObject::connect(originalTransition,&QQuickWindow::frameSwapped,originalTransition,[target](){if(target&&!target->property("presented").toBool()){target->setProperty("presented",true);originalPost("transitionPresented",QJsonArray{target->property("transitionGeneration").toInt()});}},Qt::QueuedConnection);originalTransition->show();originalTransition->requestUpdate();return true;}
 if(op=="transitionFinish"){if(!originalTransition)return false;originalTransition->setProperty("nextSource",QUrl(r.value("next").toString()));QMetaObject::invokeMethod(originalTransition,"begin");return true;}
 if(op=="attachBackground"){for(auto*b:QGuiApplication::allWindows())if(b->objectName()=="originalBackground"&&b->isVisible())return originalAttachChild(b);return false;}
 if(op=="desktop"){
  bool desktop=r.value("enabled").toBool();auto screens=QGuiApplication::screens();auto*s=QGuiApplication::primaryScreen();for(auto*screen:screens)if(screen->name()==r.value("screen").toString())s=screen;
  for(auto*b:QGuiApplication::allWindows())if(b->objectName()=="originalBackground"){b->hide();originalDetachChild(b);}
  w->hide();w->setFlags(desktop?Qt::Tool|Qt::FramelessWindowHint:Qt::Window);w->setProperty("desktopActive",desktop);w->setScreen(s);w->setColor(desktop?QColor(Qt::transparent):QColor("#e6e7e5"));
  w->setMask(desktop?QRegion(0,0,1,1):QRegion());if(desktop)w->setGeometry(s->availableGeometry());else{w->resize(1440,810);w->setPosition(s->availableGeometry().center()-QPoint(720,405));}w->show();return QString::number(qulonglong(w->winId()));
 }
 if(op=="regions"){if(w->property("desktopActive").toBool()){QRegion mask;for(auto v:r.value("regions").toArray()){auto row=v.toObject();mask+=QRect(row.value("x").toInt(),row.value("y").toInt(),row.value("w").toInt(),row.value("h").toInt());}w->setMask(mask.isEmpty()?QRegion(0,0,1,1):mask);}return true;}
 if(op=="input"){if(r.value("enabled").toBool())w->requestActivate();return true;}
 if(op=="rootInfo"){auto*s=w->screen();auto g=s->geometry();QJsonObject result{{"hwnd",QString::number(qulonglong(w->winId()))},{"screen",s->name()},{"width",g.width()*s->devicePixelRatio()},{"height",g.height()*s->devicePixelRatio()}};for(auto*b:QGuiApplication::allWindows())if(b->objectName()=="originalBackground"){result.insert("background",QString::number(qulonglong(b->winId())));auto p=b->position();result.insert("x",p.x());result.insert("y",p.y());}
#ifdef Q_OS_WIN
 RECT rect{};if(GetWindowRect(reinterpret_cast<HWND>(w->winId()),&rect)){result.insert(QStringLiteral("physicalX"),int(rect.left));result.insert(QStringLiteral("physicalY"),int(rect.top));}
#endif
 return result;}
 return QJsonValue();
}
