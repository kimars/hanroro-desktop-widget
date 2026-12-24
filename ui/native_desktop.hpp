#pragma once
#ifdef Q_OS_WIN
#ifndef NOMINMAX
#define NOMINMAX
#endif
#include <windows.h>
static BOOL CALLBACK originalFindWorker(HWND window,LPARAM value){if(FindWindowExW(window,nullptr,L"SHELLDLL_DefView",nullptr)){HWND worker=FindWindowExW(nullptr,window,L"WorkerW",nullptr);if(worker)*reinterpret_cast<HWND*>(value)=worker;}return TRUE;}
static HWND originalWorker(){HWND progman=FindWindowW(L"Progman",nullptr);if(!progman)return nullptr;DWORD_PTR result=0;SendMessageTimeoutW(progman,0x052c,0,0,SMTO_ABORTIFHUNG,1200,&result);HWND worker=nullptr;EnumWindows(originalFindWorker,reinterpret_cast<LPARAM>(&worker));if(!worker)worker=FindWindowExW(progman,nullptr,L"WorkerW",nullptr);if(!worker){SendMessageTimeoutW(progman,0x052c,0xd,1,SMTO_ABORTIFHUNG,1200,&result);worker=FindWindowExW(progman,nullptr,L"WorkerW",nullptr);}return worker;}
struct OriginalMonitorRect{QString name;RECT rect{};bool found=false;};
static BOOL CALLBACK originalFindMonitor(HMONITOR monitor,HDC,LPRECT,LPARAM value){auto*request=reinterpret_cast<OriginalMonitorRect*>(value);MONITORINFOEXW info{};info.cbSize=sizeof(info);if(GetMonitorInfoW(monitor,reinterpret_cast<MONITORINFO*>(&info))&&QString::fromWCharArray(info.szDevice)==request->name){request->rect=info.rcMonitor;request->found=true;}return TRUE;}
static bool originalAttachChild(QWindow*window){if(!window)return false;HWND child=reinterpret_cast<HWND>(window->winId()),parent=originalWorker();if(!parent)return false;LONG_PTR style=GetWindowLongPtrW(child,GWL_STYLE);SetWindowLongPtrW(child,GWL_STYLE,(style|WS_CHILD|WS_CLIPSIBLINGS|WS_CLIPCHILDREN)&~WS_POPUP);SetWindowLongPtrW(parent,GWL_STYLE,GetWindowLongPtrW(parent,GWL_STYLE)|WS_CLIPCHILDREN);SetParent(child,parent);if(GetParent(child)!=parent)return false;auto*s=window->screen();auto g=s->geometry();double d=s->devicePixelRatio();OriginalMonitorRect monitor{s->name()};EnumDisplayMonitors(nullptr,nullptr,originalFindMonitor,reinterpret_cast<LPARAM>(&monitor));RECT rect=monitor.found?monitor.rect:RECT{qRound(g.x()*d),qRound(g.y()*d),qRound((g.x()+g.width())*d),qRound((g.y()+g.height())*d)};POINT origin{rect.left,rect.top};MapWindowPoints(nullptr,parent,&origin,1);SetWindowPos(child,nullptr,origin.x,origin.y,rect.right-rect.left,rect.bottom-rect.top,SWP_NOACTIVATE|SWP_SHOWWINDOW|SWP_NOZORDER);return true;}
static void originalDetachChild(QWindow*window){if(!window)return;HWND child=reinterpret_cast<HWND>(window->winId());SetParent(child,nullptr);auto style=GetWindowLongPtrW(child,GWL_STYLE);SetWindowLongPtrW(child,GWL_STYLE,(style&~WS_CHILD)|WS_POPUP);}
#else
static bool originalAttachChild(QWindow*){return false;}
static void originalDetachChild(QWindow*){}
#endif
