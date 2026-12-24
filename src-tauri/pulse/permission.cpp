#define NOMINMAX
#include <windows.h>
#include <shellapi.h>
#include <mutex>
#include <algorithm>
#include <cmath>
#include <string>

extern "C" DWORD pulse_track(DWORD);
extern "C" unsigned pulse_read(DWORD,double*,unsigned);

namespace {
// The helper creates its own pagefile-backed output. The launcher only reads
// snapshots. No commands, executable paths or files are sent to the helper.
struct Snapshot {volatile LONG sequence; ULONGLONG tick; unsigned count; double ms[8192];};
struct Handle {
    HANDLE h=nullptr;
    ~Handle(){reset();}
    void reset(HANDLE next=nullptr){if(h)CloseHandle(h);h=next;}
};
std::wstring channel(DWORD owner,DWORD target){
    return L"Local\\NexoraPulse-"+std::to_wstring(owner)+L"-"+std::to_wstring(target);
}
std::mutex guard;
Handle child,stop;
DWORD target=0;
}
extern "C" DWORD pulse_helper(DWORD owner,DWORD pid) noexcept try {
    if(!owner||!pid||owner==pid)return ERROR_INVALID_PARAMETER;
    Handle parent{OpenProcess(SYNCHRONIZE,FALSE,owner)},game{OpenProcess(SYNCHRONIZE,FALSE,pid)};
    auto name=channel(owner,pid);
    Handle cancel{OpenEventW(SYNCHRONIZE,FALSE,(name+L"-stop").c_str())};
    if(!parent.h||!game.h||!cancel.h)return ERROR_INVALID_HANDLE;
    Handle output{CreateFileMappingW(INVALID_HANDLE_VALUE,nullptr,PAGE_READWRITE,0,sizeof(Snapshot),name.c_str())};
    if(!output.h||GetLastError()==ERROR_ALREADY_EXISTS)return ERROR_ALREADY_EXISTS;
    auto view=static_cast<Snapshot*>(MapViewOfFile(output.h,FILE_MAP_WRITE,0,0,sizeof(Snapshot)));
    if(!view)return ERROR_ACCESS_DENIED;
    auto code=pulse_track(pid);
    HANDLE watch[]={parent.h,game.h,cancel.h};
    while(!code&&WaitForMultipleObjects(3,watch,FALSE,500)==WAIT_TIMEOUT){
        InterlockedIncrement(&view->sequence);
        view->count=pulse_read(pid,view->ms,8192);
        view->tick=GetTickCount64();
        InterlockedIncrement(&view->sequence);
    }
    pulse_track(0);
    UnmapViewOfFile(view);
    return code;
}catch(...){return ERROR_GEN_FAILURE;}

extern "C" void pulse_end_helper(DWORD keep) noexcept {
    std::lock_guard<std::mutex> g(guard);
    if(target && target!=keep){
        if(stop.h)SetEvent(stop.h);
        child.reset();stop.reset();target=0;
    }
}
extern "C" DWORD pulse_request(DWORD pid) noexcept try {
    std::lock_guard<std::mutex> g(guard);
    if(!pid||target)return ERROR_BUSY;
    wchar_t exe[32768];
    auto len=GetModuleFileNameW(nullptr,exe,32768);
    if(!len||len>=32768)return ERROR_INVALID_NAME;
    auto owner=GetCurrentProcessId();
    auto name=channel(owner,pid)+L"-stop";
    stop.reset(CreateEventW(nullptr,TRUE,FALSE,name.c_str()));
    if(!stop.h||GetLastError()==ERROR_ALREADY_EXISTS){stop.reset();return ERROR_BUSY;}
    auto args=L"--pulse-trace "+std::to_wstring(owner)+L" "+std::to_wstring(pid);
    SHELLEXECUTEINFOW info{sizeof(info)};
    info.fMask=SEE_MASK_NOCLOSEPROCESS|SEE_MASK_NOASYNC;
    info.lpVerb=L"runas";info.lpFile=exe;info.lpParameters=args.c_str();info.nShow=SW_HIDE;
    if(!ShellExecuteExW(&info)||!info.hProcess){auto code=GetLastError();stop.reset();return code?code:ERROR_CANCELLED;}
    child.reset(info.hProcess);target=pid;
    return 0;
}catch(...){return ERROR_GEN_FAILURE;}

extern "C" int pulse_external(DWORD pid,double* ms,unsigned cap) noexcept try {
    std::lock_guard<std::mutex> g(guard);
    if(!target||target!=pid)return -1;
    if(WaitForSingleObject(child.h,0)!=WAIT_TIMEOUT){
        child.reset();stop.reset();target=0;return -1;
    }
    Handle file{OpenFileMappingW(FILE_MAP_READ,FALSE,channel(GetCurrentProcessId(),pid).c_str())};
    if(!file.h)return 0;
    auto v=static_cast<const Snapshot*>(MapViewOfFile(file.h,FILE_MAP_READ,0,0,sizeof(Snapshot)));
    if(!v)return 0;
    LONG seq=v->sequence;
    MemoryBarrier();
    unsigned n=std::min<unsigned>(v->count,std::min(cap,8192u));
    if(seq%2||GetTickCount64()-v->tick>2500)n=0;
    if(n)memcpy(ms,v->ms,n*sizeof(double));
    MemoryBarrier();
    if(seq!=v->sequence)n=0;
    UnmapViewOfFile(v);
    return int(n);
}catch(...){return -1;}
