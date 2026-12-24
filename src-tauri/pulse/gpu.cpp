#define NOMINMAX
#include <windows.h>
#include <dxgi1_2.h>
#include <pdh.h>
#include <pdhmsg.h>
#include <wrl/client.h>
#include <algorithm>
#include <map>
#include <mutex>
#include <vector>
#include <string>
#include "adlx/ADLX.h"
#include "adlx/IPerformanceMonitoring.h"
using Microsoft::WRL::ComPtr;
using namespace adlx;

// The C ABI uses -1 for missing data. Never mix two vendors' readings.
struct Reading {
    wchar_t name[128];
    unsigned vendor, source;
    double load, temp, watts, used, total, game;
};
template<typename Fn> Fn symbol(HMODULE dll,const char *name) {
    return dll ? reinterpret_cast<Fn>(GetProcAddress(dll,name)) : nullptr;
}
struct Module {
    HMODULE dll;
    explicit Module(const wchar_t* file):dll(LoadLibraryExW(file,nullptr,LOAD_LIBRARY_SEARCH_SYSTEM32)){}
    ~Module(){if(dll)FreeLibrary(dll);}
};
static void amd(Reading& r){
    Module m(L"amdadlx64.dll");
    auto init=symbol<ADLXInitialize_Fn>(m.dll,ADLX_INIT_FUNCTION_NAME);
    auto done=symbol<ADLXTerminate_Fn>(m.dll,"ADLXTerminate");
    IADLXSystem* sys=nullptr;
    if(!init||!done||init(ADLX_MAKE_FULL_VER(1,0,5,30),&sys)!=ADLX_OK||!sys)return;
    {
        IADLXGPUListPtr list;
        IADLXGPUPtr gpu;
        IADLXPerformanceMonitoringServicesPtr perf;
        IADLXGPUMetricsPtr data;
        if(ADLX_SUCCEEDED(sys->GetGPUs(&list)) && list && list->Size()==1 &&
           ADLX_SUCCEEDED(list->At(0,&gpu)) && gpu &&
           ADLX_SUCCEEDED(sys->GetPerformanceMonitoringServices(&perf)) && perf &&
           ADLX_SUCCEEDED(perf->GetCurrentGPUMetrics(gpu,&data)) && data){
            double v; int used; unsigned total;
            if(data->GPUUsage(&v)==ADLX_OK && v>=0 && v<=100)r.load=v;
            if(data->GPUTemperature(&v)==ADLX_OK && v>0)r.temp=v;
            if(data->GPUPower(&v)==ADLX_OK && v>0)r.watts=v;
            if(data->GPUVRAM(&used)==ADLX_OK && used>=0 && gpu->TotalVRAM(&total)==ADLX_OK && total && unsigned(used)<=total){
                r.used=used; r.total=total;
            }
            r.source=1;
        }
    }
    done();
}
static void nvidia(Reading& r){
    Module m(L"nvml.dll");
    struct Usage{unsigned gpu,memory;};
    struct Mem{unsigned long long total,free,used;};
    auto init=symbol<int(*)()>(m.dll,"nvmlInit_v2");
    auto done=symbol<int(*)()>(m.dll,"nvmlShutdown");
    auto count=symbol<int(*)(unsigned*)>(m.dll,"nvmlDeviceGetCount_v2");
    auto get=symbol<int(*)(unsigned,void**)>(m.dll,"nvmlDeviceGetHandleByIndex_v2");
    auto usage=symbol<int(*)(void*,Usage*)>(m.dll,"nvmlDeviceGetUtilizationRates");
    auto temp=symbol<int(*)(void*,unsigned,unsigned*)>(m.dll,"nvmlDeviceGetTemperature");
    auto power=symbol<int(*)(void*,unsigned*)>(m.dll,"nvmlDeviceGetPowerUsage");
    auto memory=symbol<int(*)(void*,Mem*)>(m.dll,"nvmlDeviceGetMemoryInfo");
    if(!init||!done||init()!=0)return;
    void* device=nullptr; unsigned n,v; Usage u; Mem mem;
    if(count && !count(&n) && n==1 && get && !get(0,&device) && device){
        if(usage && !usage(device,&u))r.load=u.gpu;
        if(temp && !temp(device,0,&v))r.temp=v;
        if(power && !power(device,&v))r.watts=v/1000.;
        if(memory && !memory(device,&mem)){r.used=mem.used/1048576.;r.total=mem.total/1048576.;}
        r.source=2;
    }
    done();
}
// Intel Graphics Control Library v1 ABI, restricted to one unambiguous adapter.
static void intel(Reading& r){
    Module m(L"ControlLib.dll");
    struct Init{unsigned size;BYTE version;unsigned app,flags,supported;GUID uid;};
    struct Props{unsigned size;BYTE version;unsigned type;double maxTemp;};
    using List=int(*)(void*,unsigned*,void**);
    auto init=symbol<int(*)(Init*,void**)>(m.dll,"ctlInit");
    auto close=symbol<int(*)(void*)>(m.dll,"ctlClose");
    auto devices=symbol<List>(m.dll,"ctlEnumerateDevices");
    auto sensors=symbol<List>(m.dll,"ctlEnumTemperatureSensors");
    auto props=symbol<int(*)(void*,Props*)>(m.dll,"ctlTemperatureGetProperties");
    auto read=symbol<int(*)(void*,double*)>(m.dll,"ctlTemperatureGetState");
    Init args{sizeof(Init),0,1u<<16,1,0,{}};
    void *api=nullptr,*gpu=nullptr;unsigned n=0;
    if(!init||!close||!devices||!sensors||!props||!read||init(&args,&api)||!api)return;
    if(!devices(api,&n,nullptr)&&n==1&&!devices(api,&n,&gpu)&&gpu){
        n=0;
        if(!sensors(gpu,&n,nullptr)&&n&&n<=64){
            void* ids[64]={};
            if(!sensors(gpu,&n,ids)){
                for(unsigned i=0;i<std::min(n,64u);++i){
                    Props p{sizeof(Props),0,0,0};double t;
                    if(ids[i]&&!props(ids[i],&p)&&p.type==1&&!read(ids[i],&t)&&t>0){
                        r.temp=t;r.source=3;break;
                    }
                }
            }
        }
    }
    close(api);
}
template<class F> static void values(PDH_HCOUNTER c,F add){
    DWORD size=0,count=0;
    if(!c||PdhGetFormattedCounterArrayW(c,PDH_FMT_DOUBLE,&size,&count,nullptr)!=PDH_MORE_DATA||!size||size>16777216)return;
    std::vector<BYTE> buf(size);
    auto rows=reinterpret_cast<PDH_FMT_COUNTERVALUE_ITEM_W*>(buf.data());
    if(PdhGetFormattedCounterArrayW(c,PDH_FMT_DOUBLE,&size,&count,rows))return;
    for(DWORD i=0;i<count;i++){
        auto& v=rows[i].FmtValue;
        if(v.CStatus<=1 && v.doubleValue>=0 && rows[i].szName){std::wstring name(rows[i].szName);CharLowerBuffW(name.data(),DWORD(name.size()));add(name,v.doubleValue);}
    }
}
extern "C" unsigned pulse_gpus(unsigned pid, Reading* out,unsigned capacity) try {
    static std::mutex lock;
    std::lock_guard<std::mutex> guard(lock);
    ComPtr<IDXGIFactory1> factory;
    if(FAILED(CreateDXGIFactory1(IID_PPV_ARGS(&factory))))return 0;
    std::vector<std::wstring> keys;
    std::map<unsigned,unsigned> counts;
    for(UINT i=0;keys.size()<capacity;i++){
        ComPtr<IDXGIAdapter1> adapter;
        if(FAILED(factory->EnumAdapters1(i,&adapter)))break;
        DXGI_ADAPTER_DESC1 d{};
        if(FAILED(adapter->GetDesc1(&d))||(d.Flags&DXGI_ADAPTER_FLAG_SOFTWARE))continue;
        auto& r=out[keys.size()];
        r=Reading{{},d.VendorId,0,-1,-1,-1,-1,-1,-1};
        wcsncpy_s(r.name,d.Description,_TRUNCATE);
        if(d.DedicatedVideoMemory)r.total=d.DedicatedVideoMemory/1048576.;
        wchar_t key[64];
        swprintf_s(key,L"luid_0x%08x_0x%08x_phys_0",unsigned(d.AdapterLuid.HighPart),d.AdapterLuid.LowPart);
        keys.emplace_back(key);counts[r.vendor]++;
    }
    PDH_HQUERY q=nullptr;
    if(!PdhOpenQueryW(nullptr,0,&q)){
        PDH_HCOUNTER engine=nullptr,mem=nullptr;
        PdhAddEnglishCounterW(q,L"\\GPU Engine(*)\\Utilization Percentage",0,&engine);
        PdhAddEnglishCounterW(q,L"\\GPU Adapter Memory(*)\\Dedicated Usage",0,&mem);
        PdhCollectQueryData(q);Sleep(500);PdhCollectQueryData(q);
        auto prefix=L"pid_"+std::to_wstring(pid)+L"_";
        for(size_t i=0;i<keys.size();i++){
            std::map<std::wstring,double> sums;
            auto& r=out[i];
            values(engine,[&](const std::wstring& name,double v){
                auto at=name.find(keys[i]+L"_eng_");
                if(at==std::wstring::npos)return;
                sums[name.substr(at)]+=v;
                if(pid&&name.find(prefix)==0&&name.find(L"_engtype_3d")!=std::wstring::npos)r.game=std::max(r.game,v);
            });
            for(auto& kv:sums)r.load=std::max(r.load,std::min(100.,kv.second));
            values(mem,[&](const std::wstring& name,double v){if(name==keys[i])r.used=v/1048576.;});
        }
        PdhCloseQuery(q);
    }
    for(size_t i=0;i<keys.size();i++){
        auto& r=out[i];
        if(counts[r.vendor]!=1)continue;
        if(r.vendor==0x1002)amd(r);
        if(r.vendor==0x10de)nvidia(r);
        if(r.vendor==0x8086)intel(r);
    }
    return unsigned(keys.size());
} catch(...){return 0;}
