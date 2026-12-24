#define NOMINMAX
#include <windows.h>
#include <evntrace.h>
#include <evntcons.h>
#include <algorithm>
#include <deque>
#include <map>
#include <thread>
#include <mutex>
#include <memory>

namespace {
const GUID dxgi={0xca11c036,0x0102,0x4a2d,{0xa6,0xad,0xf0,0x3c,0xfe,0xd5,0xd3,0xc9}};
struct Present {ULONGLONG chain;LONGLONG time;};
struct Session {
    struct {EVENT_TRACE_PROPERTIES p; wchar_t name[128];} config{};
    TRACEHANDLE trace=0,consumer=INVALID_PROCESSTRACE_HANDLE;
    DWORD pid=0;
    LARGE_INTEGER hz{};
    std::thread thread;
    std::mutex lock;
    std::map<DWORD,Present> pending;
    std::deque<Present> frames;
    ~Session(){
        if(trace) ControlTraceW(trace,nullptr,&config.p,EVENT_TRACE_CONTROL_STOP);
        if(consumer!=INVALID_PROCESSTRACE_HANDLE)CloseTrace(consumer);
        if(thread.joinable())thread.join();
    }
    static void WINAPI event(EVENT_RECORD* e) noexcept try {
        auto& s=*static_cast<Session*>(e->UserContext);
        auto& h=e->EventHeader;
        if(h.ProcessId!=s.pid || !IsEqualGUID(h.ProviderId,dxgi) || !e->UserData)return;
        if(h.EventDescriptor.Id==42){
            s.pending.erase(h.ThreadId);
            unsigned width=(h.Flags&EVENT_HEADER_FLAG_32_BIT_HEADER)?4:8;
            if(e->UserDataLength<width+4||s.pending.size()>1024)return;
            ULONGLONG chain=0;DWORD flags;
            memcpy(&chain,e->UserData,width);
            memcpy(&flags,static_cast<BYTE*>(e->UserData)+width,4);
            if(chain && !(flags&1))s.pending[h.ThreadId]={chain,h.TimeStamp.QuadPart};
        }else if(h.EventDescriptor.Id==43 && e->UserDataLength>=4){
            auto it=s.pending.find(h.ThreadId);
            if(it==s.pending.end())return;
            auto p=it->second;s.pending.erase(it);
            DWORD result;memcpy(&result,e->UserData,4);
            if(result!=0)return;
            std::lock_guard<std::mutex> g(s.lock);
            s.frames.push_back(p);
            while(s.frames.size()>16384||p.time-s.frames.front().time>s.hz.QuadPart*6)s.frames.pop_front();
        }
    }catch(...){}
    DWORD start(DWORD id){
        pid=id;QueryPerformanceFrequency(&hz);
        auto& p=config.p;
        p.Wnode.BufferSize=sizeof(config);
        p.Wnode.ClientContext=1;
        p.Wnode.Flags=WNODE_FLAG_TRACED_GUID;
        p.LogFileMode=EVENT_TRACE_REAL_TIME_MODE;
        p.FlushTimer=1;
        p.LoggerNameOffset=sizeof(EVENT_TRACE_PROPERTIES);
        wchar_t name[100];
        swprintf_s(name,L"NEXORA-Pulse-%lu",GetCurrentProcessId());
        TRACEHANDLE handle=0;
        auto result=StartTraceW(&handle,name,&p);
        if(result!=ERROR_SUCCESS)return result;
        trace=handle;
        EVENT_FILTER_DESCRIPTOR filter{reinterpret_cast<ULONGLONG>(&pid),sizeof(pid),EVENT_FILTER_TYPE_PID};
        ENABLE_TRACE_PARAMETERS opts{};
        opts.Version=ENABLE_TRACE_PARAMETERS_VERSION_2;
        opts.EnableFilterDesc=&filter;opts.FilterDescCount=1;
        result=EnableTraceEx2(trace,&dxgi,EVENT_CONTROL_CODE_ENABLE_PROVIDER,TRACE_LEVEL_VERBOSE,2,0,0,&opts);
        if(result!=ERROR_SUCCESS)return result;
        EVENT_TRACE_LOGFILEW log{};
        log.LoggerName=name;
        log.ProcessTraceMode=PROCESS_TRACE_MODE_REAL_TIME|PROCESS_TRACE_MODE_EVENT_RECORD|PROCESS_TRACE_MODE_RAW_TIMESTAMP;
        log.EventRecordCallback=event;
        log.Context=this;
        consumer=OpenTraceW(&log);
        if(consumer==INVALID_PROCESSTRACE_HANDLE)return GetLastError();
        thread=std::thread([this]{ProcessTrace(&consumer,1,nullptr,nullptr);});
        return 0;
    }
};
std::mutex gate;
std::unique_ptr<Session> active;
}
// Zero PID disarms the session. Never stop another process's trace.
extern "C" DWORD pulse_track(DWORD pid) noexcept try {
    std::lock_guard<std::mutex> g(gate);
    if(active&&active->pid==pid)return 0;
    active.reset();
    if(!pid)return 0;
    auto s=std::make_unique<Session>();
    auto code=s->start(pid);
    if(!code)active=std::move(s);
    return code;
}catch(...){return ERROR_GEN_FAILURE;}
extern "C" unsigned pulse_read(DWORD pid,double* ms,unsigned cap) noexcept try {
    std::lock_guard<std::mutex> g(gate);
    if(!active||active->pid!=pid)return 0;
    auto& s=*active;
    std::lock_guard<std::mutex> guard(s.lock);
    LARGE_INTEGER now;QueryPerformanceCounter(&now);
    auto hz=s.hz.QuadPart;
    std::map<ULONGLONG,unsigned> counts;
    unsigned peak=0;ULONGLONG chain=0;
    for(auto& p:s.frames)if(now.QuadPart-p.time<=hz*5){
        auto n=++counts[p.chain];
        if(n>peak){peak=n;chain=p.chain;}
    }
    unsigned count=0;LONGLONG last=0;
    for(auto& p:s.frames)if(p.chain==chain&&now.QuadPart-p.time<=hz*5){
        if(last&&p.time>last&&count<cap)ms[count++]=1000.*(p.time-last)/hz;
        last=p.time;
    }
    return now.QuadPart-last<=2*hz?count:0;
}catch(...){return 0;}

#ifdef PULSE_TESTS
// Feed Windows-format records through the same filter and pairing code without ETW permissions.
extern "C" int pulse_fixture() {
    Session s;s.pid=7;s.hz.QuadPart=1000;
    EVENT_RECORD e{};e.UserContext=&s;
    auto& h=e.EventHeader;h.ProviderId=dxgi;h.ThreadId=12;
    struct { ULONGLONG chain; DWORD flags; DWORD sync; } payload{9,0,1};
    auto pair=[&](DWORD pid,DWORD flags,DWORD result){
        payload.flags=flags;h.ProcessId=pid;h.TimeStamp.QuadPart+=16;
        h.EventDescriptor.Id=42;e.UserData=&payload;e.UserDataLength=sizeof(payload);Session::event(&e);
        h.EventDescriptor.Id=43;e.UserData=&result;e.UserDataLength=4;Session::event(&e);
    };
    pair(8,0,0);pair(7,1,0);pair(7,0,0x087a0001);
    if(!s.frames.empty())return 0;
    pair(7,0,0);pair(7,0,0);
    return s.frames.size()==2&&s.frames[0].chain==9&&s.frames[1].time-s.frames[0].time==16;
}
#endif
