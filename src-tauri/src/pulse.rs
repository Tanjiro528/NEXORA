use serde_json::{json, Value};

#[repr(C)]
#[derive(Copy, Clone)]
struct Gpu {
    name: [u16; 128],
    vendor: u32,
    source: u32,
    load: f64,
    temp: f64,
    watts: f64,
    used: f64,
    total: f64,
    game: f64,
}
extern "C" {
    fn pulse_gpus(pid: u32, out: *mut Gpu, count: u32) -> u32;
}
fn valid(x: f64, max: f64) -> Option<f64> {
    (x.is_finite() && x >= 0. && x <= max).then_some((x * 10.).round() / 10.)
}
fn adapters(pid: u32) -> Vec<Value> {
    let mut buf = [std::mem::MaybeUninit::<Gpu>::uninit(); 16];
    // C++ initializes only the returned prefix of this fixed-size output buffer.
    let n = unsafe { pulse_gpus(pid, buf.as_mut_ptr().cast(), buf.len() as u32) };
    buf.iter().take(n as usize).map(|raw|{
        let g=unsafe{raw.assume_init_ref()};
        let name=String::from_utf16_lossy(&g.name[..g.name.iter().position(|v|*v==0).unwrap_or(128)]);
        let source=match g.source{1=>"AMD ADLX",2=>"NVIDIA NVML",3=>"Intel IGCL",_=>"Windows GPU counters"};
        let mem=if g.total>0. && g.used>=0. {valid(g.used*100./g.total,100.)}else{None};
        json!({"adapter":name,"source":source,"gpu":valid(g.load,100.),"gpuTemp":valid(g.temp,149.).filter(|v|*v>0.),
        "gpuPower":valid(g.watts,3000.),"vram":mem,"used":valid(g.used,1e7),"total":valid(g.total,1e7),
        "game":valid(g.game,100.)})
    }).collect()
}
fn choose(cards: &[Value], game: bool) -> Option<&Value> {
    if cards.len() == 1 {
        return cards.first();
    }
    let key = if game { "game" } else { "gpu" };
    let mut best = None;
    let mut peak = if game { 0. } else { -1. };
    for card in cards {
        let Some(n) = card[key].as_f64() else {
            continue;
        };
        if n > peak {
            best = Some(card);
            peak = n;
        } else if game && n == peak {
            best = None
        }
    }
    best
}
pub fn enrich(m: &mut Value, pid: u32) {
    let cards = adapters(pid);
    if let Some(card) = choose(&cards, pid != 0) {
        for k in [
            "gpu", "gpuTemp", "gpuPower", "vram", "adapter", "source", "game",
        ] {
            m[k] = card[k].clone();
        }
    }
    if pid == 0 {
        m["cards"] = json!(cards);
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn game_beats_system_load() {
        let mut cards = vec![json!({"gpu":99,"game":0}), json!({"gpu":50,"game":32})];
        assert_eq!(choose(&cards, true).unwrap()["gpu"], 50);
        assert_eq!(choose(&cards, false).unwrap()["gpu"], 99);
        cards[1]["game"] = json!(0);
        assert!(choose(&cards, true).is_none());
        assert!(valid(-1., 100.).is_none());
    }
    #[test]
    #[ignore]
    fn hardware_probe() {
        let cards = adapters(
            std::env::var("PULSE_TEST_PID")
                .ok()
                .and_then(|v| v.parse().ok())
                .unwrap_or(0),
        );
        println!("{}", json!(cards));
        assert!(!cards.is_empty());
        println!("Trace start {}", track(std::process::id()));
        track(0);
    }
}
extern "C" {
    fn pulse_request(pid: u32) -> u32;
    fn pulse_helper(owner: u32, pid: u32) -> u32;
    fn pulse_end_helper(keep: u32);
    fn pulse_external(pid: u32, out: *mut f64, cap: u32) -> i32;
    fn pulse_track(pid: u32) -> u32;
    fn pulse_read(pid: u32, out: *mut f64, cap: u32) -> u32;
}
pub fn helper_entry() {
    let mut args = std::env::args_os().skip(1);
    if args.next().as_deref() != Some(std::ffi::OsStr::new("--pulse-trace")) {
        return;
    }
    let mut number = || {
        args.next()
            .and_then(|s| s.to_str()?.parse::<u32>().ok())
            .unwrap_or_default()
    };
    let (owner, pid) = (number(), number());
    std::process::exit(unsafe { pulse_helper(owner, pid) } as i32);
}
pub fn request(pid: u32) -> u32 {
    unsafe { pulse_request(pid) }
}
pub fn track(pid: u32) -> u32 {
    unsafe {
        pulse_end_helper(pid);
        if pid != 0 && pulse_external(pid, std::ptr::null_mut(), 0) >= 0 {
            return 0;
        }
        pulse_track(pid)
    }
}
pub fn frames(pid: u32, m: &mut Value) {
    let mut times = vec![0.; 16384];
    let n = unsafe {
        let external = pulse_external(pid, times.as_mut_ptr(), times.len() as u32);
        if external >= 0 {
            external as usize
        } else {
            pulse_read(pid, times.as_mut_ptr(), times.len() as u32) as usize
        }
    };
    for k in ["fps", "low", "frameMs", "spikes"] {
        if let Some(fields) = m.as_object_mut() {
            fields.remove(k);
        }
    }
    if n <= times.len() {
        analyze(&mut times[..n], m);
    }
}
fn analyze(times: &mut [f64], m: &mut Value) {
    if times.len() < 6 || times.iter().any(|n| !n.is_finite() || *n <= 0.) {
        return;
    }
    times.sort_unstable_by(f64::total_cmp);
    let mean = times.iter().sum::<f64>() / times.len() as f64;
    let threshold = 50f64.max(2. * times[times.len() / 2]);
    m["frameMs"] = json!(mean);
    m["fps"] = json!(1000. / mean);
    m["spikes"] = json!(times.iter().filter(|&&v| v > threshold).count());
    if times.len() >= 100 {
        let n = times.len().div_ceil(100);
        m["low"] = json!(1000. * n as f64 / times[times.len() - n..].iter().sum::<f64>());
    }
}
#[test]
fn frame_distribution() {
    let mut m = json!({});
    let mut times = [10.; 200];
    times[0] = 90.;
    analyze(&mut times, &mut m);
    assert_eq!(m["low"], 20.);
    assert_eq!(m["spikes"], 1);
    assert_eq!(m["frameMs"], 10.4);
    let mut short = json!({});
    analyze(&mut times[..12], &mut short);
    assert!(short["low"].is_null());
    assert_eq!(short["fps"], 100.);
    let mut bad = json!({});
    analyze(&mut [0.; 100], &mut bad);
    assert!(bad["fps"].is_null());
}

#[cfg(all(test, pulse_fixture))]
#[test]
fn dxgi_pair_filter() {
    extern "C" {
        fn pulse_fixture() -> i32;
    }
    assert_eq!(unsafe { pulse_fixture() }, 1);
}
