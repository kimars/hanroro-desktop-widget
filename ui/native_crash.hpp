#pragma once
#ifdef Q_OS_WIN
#include <windows.h>
#include <dbghelp.h>
#include <cstdio>
#include <atomic>
#pragma comment(lib, "dbghelp.lib")
static QString originalCrashPath;
static LONG WINAPI originalUnhandled(EXCEPTION_POINTERS* exception) {
 static std::atomic_flag writing=ATOMIC_FLAG_INIT;
 if(writing.test_and_set())return EXCEPTION_CONTINUE_SEARCH;
 FILE* file=nullptr;
 _wfopen_s(&file,reinterpret_cast<const wchar_t*>(originalCrashPath.utf16()),L"ab");
 if(!file)return EXCEPTION_CONTINUE_SEARCH;
 fprintf(file,"exception=0x%08lx address=%p image-base=0x%llx\n",exception->ExceptionRecord->ExceptionCode,exception->ExceptionRecord->ExceptionAddress,reinterpret_cast<unsigned long long>(GetModuleHandleW(nullptr)));
 HANDLE process=GetCurrentProcess();
 SymSetOptions(SYMOPT_UNDNAME|SYMOPT_LOAD_LINES|SYMOPT_DEFERRED_LOADS);
 auto search=QCoreApplication::applicationDirPath().toLocal8Bit();
 SymInitialize(process,search.constData(),TRUE);
 CONTEXT context=*exception->ContextRecord;
 STACKFRAME64 frame{};
 frame.AddrPC.Offset=context.Rip;frame.AddrPC.Mode=AddrModeFlat;
 frame.AddrFrame.Offset=context.Rbp;frame.AddrFrame.Mode=AddrModeFlat;
 frame.AddrStack.Offset=context.Rsp;frame.AddrStack.Mode=AddrModeFlat;
 for(int i=0;i<64&&frame.AddrPC.Offset;++i){
  alignas(SYMBOL_INFO) char storage[sizeof(SYMBOL_INFO)+MAX_SYM_NAME]{};
  auto*symbol=reinterpret_cast<SYMBOL_INFO*>(storage);symbol->SizeOfStruct=sizeof(SYMBOL_INFO);symbol->MaxNameLen=MAX_SYM_NAME;
  DWORD64 displacement=0;
  fprintf(file,"%02d 0x%llx %s",i,frame.AddrPC.Offset,SymFromAddr(process,frame.AddrPC.Offset,&displacement,symbol)?symbol->Name:"?");
  IMAGEHLP_LINE64 line{};line.SizeOfStruct=sizeof(line);DWORD offset=0;
  if(SymGetLineFromAddr64(process,frame.AddrPC.Offset,&offset,&line))fprintf(file," %s:%lu",line.FileName,line.LineNumber);
  fputc('\n',file);fflush(file);
  if(!StackWalk64(IMAGE_FILE_MACHINE_AMD64,process,GetCurrentThread(),&frame,&context,nullptr,SymFunctionTableAccess64,SymGetModuleBase64,nullptr))break;
 }
 fclose(file);
 return EXCEPTION_CONTINUE_SEARCH;
}
static void originalInstallCrashLog(const QString&path){originalCrashPath=path;SetUnhandledExceptionFilter(originalUnhandled);}
#else
static void originalInstallCrashLog(const QString&){}
#endif
