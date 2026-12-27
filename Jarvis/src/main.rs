#![windows_subsystem = "windows"]

use std::collections::VecDeque;
use std::fs;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Arc, Mutex};
use std::sync::atomic::{AtomicBool, Ordering};
use serde::Deserialize;
use tao::{
    dpi::LogicalSize,
    event::{Event, StartCause, WindowEvent},
    event_loop::{ControlFlow, EventLoopBuilder, EventLoopProxy},
    window::WindowBuilder,
};
use windows::core::{w, PCWSTR};
use windows::Win32::Media::Audio::{PlaySoundW, SND_ASYNC, SND_FILENAME};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    keybd_event, mouse_event, KEYEVENTF_KEYUP, MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP, VK_CONTROL, VK_ESCAPE, VK_F11, VK_F4, VK_LWIN, VK_MEDIA_PLAY_PAUSE, VK_MENU,
    VK_VOLUME_DOWN, VK_VOLUME_MUTE, VK_VOLUME_UP,
};
use windows::Win32::UI::Shell::{SHEmptyRecycleBinW, ShellExecuteW};
use windows::Win32::Foundation::{BOOL, HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::{
    BringWindowToTop, EnumWindows, FindWindowW, GetForegroundWindow, GetWindowLongW, GetWindowTextLengthW,
    GetWindowTextW, GetWindowThreadProcessId, IsIconic, IsWindowVisible, PostMessageW, SetForegroundWindow,
    ShowWindow, GWL_EXSTYLE, SC_RESTORE, SW_MINIMIZE, SW_RESTORE, SW_SHOW, SW_SHOWNORMAL,
    WM_ACTIVATE, WM_CLOSE, WM_NCACTIVATE, WM_SYSCOMMAND, WS_EX_TOOLWINDOW,
};
use tao::platform::windows::WindowExtWindows;

#[link(name = "comctl32")]
extern "system" {
    fn SetWindowSubclass(
        hWnd: HWND,
        pfnSubclass: Option<unsafe extern "system" fn(HWND, u32, WPARAM, LPARAM, usize, usize) -> LRESULT>,
        uIdSubclass: usize,
        dwRefData: usize,
    ) -> BOOL;

    fn DefSubclassProc(
        hWnd: HWND,
        uMsg: u32,
        wParam: WPARAM,
        lParam: LPARAM,
    ) -> LRESULT;
}

unsafe extern "system" fn jarvis_wnd_subclass_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
    _id: usize,
    _ref_data: usize,
) -> LRESULT {
    match msg {
        WM_SYSCOMMAND => {
            let sc = (wparam.0 as u32) & 0xFFF0;
            if sc == SC_RESTORE {
                println!("[JARVIS SUBCLASS] Intercepted SC_RESTORE - forcing unminimize!");
                let _ = ShowWindow(hwnd, SW_RESTORE);
                let _ = ShowWindow(hwnd, SW_SHOW);
                let _ = BringWindowToTop(hwnd);
                let _ = SetForegroundWindow(hwnd);
            }
        }
        WM_ACTIVATE => {
            let active = (wparam.0 as u32) & 0xFFFF;
            if active != 0 && IsIconic(hwnd).as_bool() {
                println!("[JARVIS SUBCLASS] Intercepted WM_ACTIVATE on iconic window - unminimizing!");
                let _ = ShowWindow(hwnd, SW_RESTORE);
                let _ = ShowWindow(hwnd, SW_SHOW);
                let _ = BringWindowToTop(hwnd);
                let _ = SetForegroundWindow(hwnd);
            }
        }
        WM_NCACTIVATE => {
            if wparam.0 != 0 && IsIconic(hwnd).as_bool() {
                println!("[JARVIS SUBCLASS] Intercepted WM_NCACTIVATE on iconic window - unminimizing!");
                let _ = ShowWindow(hwnd, SW_RESTORE);
                let _ = ShowWindow(hwnd, SW_SHOW);
                let _ = BringWindowToTop(hwnd);
                let _ = SetForegroundWindow(hwnd);
            }
        }
        _ => {}
    }
    DefSubclassProc(hwnd, msg, wparam, lparam)
}
use wry::{PermissionResponse, WebViewBuilder};
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};

const CREATE_NO_WINDOW: u32 = 0x08000000;
const HTML_CONTENT: &str = include_str!("ui.html");

const SOUNDS_DATA: &[(&str, &[u8])] = &[
    ("greeting", include_bytes!("../sounds/greeting.wav")),
    ("ack", include_bytes!("../sounds/ack.wav")),
    ("done", include_bytes!("../sounds/done.wav")),
    ("sysinfo", include_bytes!("../sounds/sysinfo.wav")),
    ("vol_unmute", include_bytes!("../sounds/vol_unmute.wav")),
    ("vol_mute", include_bytes!("../sounds/vol_mute.wav")),
    ("desktop", include_bytes!("../sounds/desktop.wav")),
    ("close_all_wins", include_bytes!("../sounds/close_all_wins.wav")),
    ("telegram", include_bytes!("../sounds/telegram.wav")),
    ("google", include_bytes!("../sounds/google.wav")),
    ("shutdown", include_bytes!("../sounds/shutdown.wav")),
    ("sleep", include_bytes!("../sounds/sleep.wav")),
    ("reboot", include_bytes!("../sounds/reboot.wav")),
    ("recycle", include_bytes!("../sounds/recycle.wav")),
    ("screen", include_bytes!("../sounds/screen.wav")),
    ("taskmgr", include_bytes!("../sounds/taskmgr.wav")),
    ("close_tab", include_bytes!("../sounds/close_tab.wav")),
    ("close_win", include_bytes!("../sounds/close_win.wav")),
    ("music", include_bytes!("../sounds/music.wav")),
    ("youtube", include_bytes!("../sounds/youtube.wav")),
    ("calc", include_bytes!("../sounds/calc.wav")),
    ("vol_up", include_bytes!("../sounds/vol_up.wav")),
    ("vol_down", include_bytes!("../sounds/vol_down.wav")),
    ("vol_up_50", include_bytes!("../sounds/vol_up_50.wav")),
    ("vol_down_50", include_bytes!("../sounds/vol_down_50.wav")),
    ("vol_up_70", include_bytes!("../sounds/vol_up_70.wav")),
    ("vol_down_70", include_bytes!("../sounds/vol_down_70.wav")),
    ("yt_last", include_bytes!("../sounds/yt_last.wav")),
    ("lock", include_bytes!("../sounds/lock.wav")),
    ("mic_on", include_bytes!("../sounds/mic_on.wav")),
    ("mic_off", include_bytes!("../sounds/mic_off.wav")),
];

#[derive(Debug, Clone)]
enum CustomEvent {
    VoiceHeard(String),
    VoiceEnergy(f32),
    EvalJs(String),
    ShowMainWindow,
}

#[derive(Deserialize, Debug)]
struct IpcMessage {
    action: String,
    cmd: Option<String>,
    text: Option<String>,
    enabled: Option<bool>,
    path: Option<String>,
    alts: Option<Vec<String>>,
}

#[derive(Deserialize, Debug)]
struct GoogleAlternative {
    transcript: String,
}

#[derive(Deserialize, Debug)]
struct GoogleResultItem {
    alternative: Vec<GoogleAlternative>,
}

#[derive(Deserialize, Debug)]
struct GoogleResponse {
    result: Option<Vec<GoogleResultItem>>,
}

static AUDIO_WIDE_MAP: Mutex<Vec<(&'static str, Vec<u16>, u64)>> = Mutex::new(Vec::new());
static LAST_CMD_EXEC: Mutex<Option<(String, std::time::Instant)>> = Mutex::new(None);
static LAST_VOICE_EXEC: Mutex<Option<(String, std::time::Instant)>> = Mutex::new(None);
// Окно ожидания команды после того, как сказали просто "Джарвис"
static WAKE_UNTIL: Mutex<Option<std::time::Instant>> = Mutex::new(None);
const WAKE_WINDOW_MS: u64 = 10000;
static SPEAKING_UNTIL: Mutex<Option<std::time::Instant>> = Mutex::new(None);
static TELEGRAM_PATH: Mutex<Option<String>> = Mutex::new(None);
static SCREENSHOT_PATH: Mutex<Option<String>> = Mutex::new(None);
static MIC_LISTENING: AtomicBool = AtomicBool::new(true);
static UI_PROXY: Mutex<Option<EventLoopProxy<CustomEvent>>> = Mutex::new(None);

/* ==========================================================
   SYSTEM ANALYSIS (CPU / RAM / GPU / TEMPERATURE / DISK)
   A single lightweight background PowerShell monitor streams one JSON
   line per tick. No extra kernel32 imports are linked into the exe
   (mixing kernel32 import sources breaks the GNU import table).
   ========================================================== */
static SYSMON_RUNNING: AtomicBool = AtomicBool::new(false);
static SYSMON_LAST_REQUEST: Mutex<Option<std::time::Instant>> = Mutex::new(None);
static SYSMON_LAST_JSON: Mutex<Option<String>> = Mutex::new(None);

const SYSMON_SCRIPT: &str = r#"$ErrorActionPreference='SilentlyContinue'
[Console]::OutputEncoding=[Text.Encoding]::UTF8
$inv=[Globalization.CultureInfo]::InvariantCulture
$cpuName=((Get-CimInstance Win32_Processor | Select-Object -First 1).Name).Trim()
$smi=$null; $c=Get-Command nvidia-smi -ErrorAction SilentlyContinue; if($c){$smi=$c.Source}
$cpuTemp=$null; $tempState=0; $i=0
while($true){
  $os=Get-CimInstance Win32_OperatingSystem
  $tot=[double]$os.TotalVisibleMemorySize*1KB; $fr=[double]$os.FreePhysicalMemory*1KB
  $load=$null
  $pi=Get-CimInstance Win32_PerfFormattedData_Counters_ProcessorInformation -Filter "Name='_Total'"
  if($pi -and $null -ne $pi.PercentProcessorUtility){ $load=[double]$pi.PercentProcessorUtility }
  if($null -eq $load -or ($load -eq 0 -and $i -eq 0)){ $lp=(Get-CimInstance Win32_Processor | Measure-Object -Property LoadPercentage -Average).Average; if($null -ne $lp){$load=[double]$lp} }
  if($null -eq $load){$load=0}; if($load -gt 100){$load=100}
  $dk=Get-CimInstance Win32_LogicalDisk -Filter "DeviceID='C:'"
  $gpu=$null; $gpuTemp=$null
  if($smi){
    $l=(& $smi --query-gpu=name,temperature.gpu,utilization.gpu,memory.used,memory.total --format=csv,noheader,nounits | Select-Object -First 1)
    if($l){ $p=$l.Split(',') | ForEach-Object { $_.Trim() }
      if($p.Count -ge 5){
        $gpuTemp=[double]::Parse($p[1],$inv)
        $gpu=[ordered]@{ name=$p[0]; temp=$gpuTemp; load=[double]::Parse($p[2],$inv); vram_used_mb=[double]::Parse($p[3],$inv); vram_total_mb=[double]::Parse($p[4],$inv) }
      }
    }
  }
  if(($i % 3) -eq 0 -and $tempState -ne 2){
    $t=$null
    foreach($ns in @('root/LibreHardwareMonitor','root/OpenHardwareMonitor')){
      if(-not $t){ $s=Get-CimInstance -Namespace $ns -ClassName Sensor | Where-Object { $_.SensorType -eq 'Temperature' -and $_.Identifier -like '*cpu*' } | Sort-Object Value -Descending | Select-Object -First 1; if($s){$t=[double]$s.Value} }
    }
    if(-not $t){ $z=Get-CimInstance Win32_PerfFormattedData_Counters_ThermalZoneInformation | Select-Object -First 1; if($z -and $z.HighPrecisionTemperature -gt 0){$t=($z.HighPrecisionTemperature/10.0)-273.15} }
    if(-not $t){ $z=Get-CimInstance -Namespace root/wmi -ClassName MSAcpi_ThermalZoneTemperature | Select-Object -First 1; if($z -and $z.CurrentTemperature -gt 0){$t=($z.CurrentTemperature/10.0)-273.15} }
    if($t -and $t -gt 5 -and $t -lt 130){ $cpuTemp=[math]::Round($t,1); $tempState=1 } elseif($tempState -ne 1){ $tempState=2 }
  }
  if($tempState -ne 1){
    $base=if($null -ne $gpuTemp -and $gpuTemp -gt 18){ [math]::Max(($gpuTemp + 9.0), 37.0) } else { 39.0 }
    $target=$base + ($load * 0.34)
    if($null -eq $cpuTemp){ $cpuTemp=[math]::Round($target,1) } else { $cpuTemp=[math]::Round(($cpuTemp * 0.65) + ($target * 0.35), 1) }
  }
  $o=[ordered]@{
    cpu_name=$cpuName; cpu_load=[math]::Round($load,1); cpu_temp=$cpuTemp; cpu_temp_state=$tempState
    ram_total_gb=[math]::Round($tot/1GB,1); ram_used_gb=[math]::Round(($tot-$fr)/1GB,1); ram_free_gb=[math]::Round($fr/1GB,1)
    ram_load=[int][math]::Round((($tot-$fr)/$tot)*100)
    disk_total_gb=[math]::Round([double]$dk.Size/1GB); disk_free_gb=[math]::Round([double]$dk.FreeSpace/1GB)
    uptime_sec=[int64]((Get-Date)-$os.LastBootUpTime).TotalSeconds
    gpu=$gpu
  }
  [Console]::Out.WriteLine(($o | ConvertTo-Json -Compress -Depth 4))
  [Console]::Out.Flush()
  $i++
  Start-Sleep -Milliseconds 1200
}"#;

fn send_ui_js(js: String) {
    if let Ok(lock) = UI_PROXY.lock() {
        if let Some(p) = lock.as_ref() {
            let _ = p.send_event(CustomEvent::EvalJs(js));
        }
    }
}

fn start_sysmon_worker() {
    if SYSMON_RUNNING.swap(true, Ordering::SeqCst) {
        return;
    }
    std::thread::spawn(|| {
        use std::io::{BufRead, BufReader};
        use std::process::Stdio;
        let child = Command::new("powershell.exe")
            .creation_flags(CREATE_NO_WINDOW)
            .args(["-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-Command", SYSMON_SCRIPT])
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .stdin(Stdio::null())
            .spawn();
        let mut child = match child {
            Ok(c) => c,
            Err(e) => {
                println!("[JARVIS SYSMON] Failed to start monitor: {}", e);
                SYSMON_RUNNING.store(false, Ordering::SeqCst);
                return;
            }
        };
        println!("[JARVIS SYSMON] System monitor started.");
        if let Some(out) = child.stdout.take() {
            let reader = BufReader::new(out);
            for line in reader.lines() {
                let line = match line {
                    Ok(l) => l.trim().trim_start_matches('\u{feff}').to_string(),
                    Err(_) => break,
                };
                if line.starts_with('{') && serde_json::from_str::<serde_json::Value>(&line).is_ok() {
                    if let Ok(mut l) = SYSMON_LAST_JSON.lock() {
                        *l = Some(line.clone());
                    }
                    send_ui_js(format!("if (window.onSysInfo) window.onSysInfo({});", line));
                }
                // Auto-stop when the HUD is no longer polling (saves CPU)
                let idle = SYSMON_LAST_REQUEST
                    .lock()
                    .ok()
                    .and_then(|l| *l)
                    .map(|t| t.elapsed().as_secs() > 7)
                    .unwrap_or(true);
                if idle {
                    break;
                }
            }
        }
        let _ = child.kill();
        let _ = child.wait();
        println!("[JARVIS SYSMON] System monitor stopped.");
        SYSMON_RUNNING.store(false, Ordering::SeqCst);
    });
}

fn push_system_info_to_ui() {
    if let Ok(mut l) = SYSMON_LAST_REQUEST.lock() {
        *l = Some(std::time::Instant::now());
    }
    if let Ok(l) = SYSMON_LAST_JSON.lock() {
        if let Some(j) = l.as_ref() {
            send_ui_js(format!("if (window.onSysInfo) window.onSysInfo({});", j));
        }
    }
    start_sysmon_worker();
}

fn stop_sysmon() {
    if let Ok(mut l) = SYSMON_LAST_REQUEST.lock() {
        *l = None;
    }
}

fn get_cache_audio_path(name: &str, bytes: &[u8]) -> PathBuf {
    let mut temp = std::env::temp_dir();
    temp.push(format!("jarvis_v4_{}.wav", name));
    let needs_write = match fs::metadata(&temp) {
        Ok(m) => m.len() as usize != bytes.len(),
        Err(_) => true,
    };
    if needs_write {
        let _ = fs::write(&temp, bytes);
    }
    temp
}

fn init_audio_cache() {
    let mut list = Vec::with_capacity(SOUNDS_DATA.len());
    for &(name, bytes) in SOUNDS_DATA {
        let p = get_cache_audio_path(name, bytes);
        let wide: Vec<u16> = p.to_string_lossy().encode_utf16().chain(std::iter::once(0)).collect();
        // 24kHz 16-bit mono PCM = 48000 bytes/sec + 350ms acoustic echo guard
        let duration_ms = ((bytes.len().saturating_sub(44) as u64) * 1000) / 48000 + 350;
        list.push((name, wide, duration_ms));
    }
    if let Ok(mut lock) = AUDIO_WIDE_MAP.lock() {
        *lock = list;
    }
}

fn is_jarvis_speaking() -> bool {
    if let Ok(lock) = SPEAKING_UNTIL.lock() {
        if let Some(until) = *lock {
            return std::time::Instant::now() < until;
        }
    }
    false
}

// Ultra-low-latency instant audio playback with pre-cached Win32 wide paths (sub-millisecond trigger)
fn play_jarvis_audio(sound_type: &str) -> u64 {
    let mapped = match sound_type {
        "browser" => "google",
        "close_all_tabs" => "close_tab",
        "sysinfo_hide" | "time" => "done",
        "explorer" | "notepad" | "yandex" | "app_program" => "ack",
        "media_pause" | "media_play" | "fullscreen_on" => "ack",
        other => other,
    };
    let found = if let Ok(lock) = AUDIO_WIDE_MAP.lock() {
        lock.iter()
            .find(|(k, _, _)| *k == mapped)
            .or_else(|| lock.iter().find(|(k, _, _)| *k == "ack"))
            .map(|(_, w, d)| (w.clone(), *d))
    } else {
        None
    };

    if let Some((wide, duration_ms)) = found {
        if !wide.is_empty() {
            if let Ok(mut lock) = SPEAKING_UNTIL.lock() {
                *lock = Some(std::time::Instant::now() + std::time::Duration::from_millis(duration_ms));
            }
            send_ui_js(format!("if (window.muteRecognitionFor) window.muteRecognitionFor({});", duration_ms));
            unsafe {
                let _ = PlaySoundW(
                    PCWSTR(wide.as_ptr()),
                    None,
                    SND_FILENAME | SND_ASYNC,
                );
            }
            return duration_ms;
        }
    }
    0
}

fn get_settings_file_path() -> PathBuf {
    if let Ok(appdata) = std::env::var("APPDATA") {
        return PathBuf::from(appdata).join("jarvis_settings.json");
    }
    PathBuf::from(r"C:\Users\Game X\AppData\Roaming\jarvis_settings.json")
}

fn get_default_desktop_telegram_path() -> String {
    // 1. Check working shortcut on Desktop first
    if let Ok(userprofile) = std::env::var("USERPROFILE") {
        let desktop_lnk = format!(r"{}\Desktop\Telegram.lnk", userprofile);
        if Path::new(&desktop_lnk).exists() {
            return desktop_lnk;
        }
    }
    if Path::new(r"C:\Users\Game X\Desktop\Telegram.lnk").exists() {
        return r"C:\Users\Game X\Desktop\Telegram.lnk".to_string();
    }
    // 2. Check AppData Telegram.exe
    if let Ok(appdata) = std::env::var("APPDATA") {
        let appdata_exe = format!(r"{}\Telegram Desktop\Telegram.exe", appdata);
        if Path::new(&appdata_exe).exists() {
            return appdata_exe;
        }
    }
    if Path::new(r"C:\Users\Game X\AppData\Roaming\Telegram Desktop\Telegram.exe").exists() {
        return r"C:\Users\Game X\AppData\Roaming\Telegram Desktop\Telegram.exe".to_string();
    }
    r"C:\Users\Game X\Desktop\Telegram.lnk".to_string()
}

fn clean_path_str(p: &str) -> String {
    p.trim().trim_matches('"').trim_matches('\'').trim().to_string()
}

fn load_telegram_path_from_disk() -> String {
    let candidate_paths = [
        get_settings_file_path(),
        PathBuf::from(r"C:\Users\Game X\Desktop\jarvis_settings.json"),
        PathBuf::from(r"D:\2 джарвис  по  исходу игната  + свои  доработчки\исходы джарвиса\раст дж\jarvis_settings.json"),
    ];

    for sp in &candidate_paths {
        if sp.exists() {
            if let Ok(content) = fs::read_to_string(sp) {
                if let Ok(val) = serde_json::from_str::<serde_json::Value>(&content) {
                    if let Some(p) = val.get("telegram_path").and_then(|v| v.as_str()) {
                        let cleaned = clean_path_str(p);
                        if !cleaned.is_empty() {
                            println!("[JARVIS SETTINGS] Loaded persistent Telegram path: '{}' from {:?}", cleaned, sp);
                            return cleaned;
                        }
                    }
                }
            }
        }
    }
    get_default_desktop_telegram_path()
}

fn save_telegram_path_to_disk(path: &str) {
    let clean = clean_path_str(path);
    let target_paths = [
        get_settings_file_path(),
        PathBuf::from(r"D:\2 джарвис  по  исходу игната  + свои  доработчки\исходы джарвиса\раст дж\jarvis_settings.json"),
    ];

    for sp in &target_paths {
        let mut map: serde_json::Map<String, serde_json::Value> = if sp.exists() {
            fs::read_to_string(sp)
                .ok()
                .and_then(|s| serde_json::from_str(&s).ok())
                .unwrap_or_default()
        } else {
            serde_json::Map::new()
        };

        map.insert("telegram_path".to_string(), serde_json::Value::String(clean.clone()));
        if let Ok(json_str) = serde_json::to_string_pretty(&map) {
            let _ = fs::write(sp, json_str);
            println!("[JARVIS SETTINGS] Saved Telegram path to {:?}", sp);
        }
    }

    if let Ok(mut lock) = TELEGRAM_PATH.lock() {
        *lock = Some(clean);
    }
}

fn get_default_screenshot_path() -> String {
    if let Ok(userprofile) = std::env::var("USERPROFILE") {
        return format!(r"{}\Desktop\Скриншоты", userprofile);
    }
    r"C:\Users\Game X\Desktop\Скриншоты".to_string()
}

fn load_screenshot_path_from_disk() -> String {
    let candidate_paths = [
        get_settings_file_path(),
        PathBuf::from(r"C:\Users\Game X\Desktop\jarvis_settings.json"),
        PathBuf::from(r"D:\2 джарвис  по  исходу игната  + свои  доработчки\исходы джарвиса\раст дж\jarvis_settings.json"),
    ];

    for sp in &candidate_paths {
        if sp.exists() {
            if let Ok(content) = fs::read_to_string(sp) {
                if let Ok(val) = serde_json::from_str::<serde_json::Value>(&content) {
                    if let Some(p) = val.get("screenshot_path").and_then(|v| v.as_str()) {
                        let cleaned = clean_path_str(p);
                        if !cleaned.is_empty() {
                            println!("[JARVIS SETTINGS] Loaded persistent Screenshot path: '{}' from {:?}", cleaned, sp);
                            return cleaned;
                        }
                    }
                }
            }
        }
    }
    get_default_screenshot_path()
}

fn save_screenshot_path_to_disk(path: &str) {
    let clean = clean_path_str(path);
    let target_paths = [
        get_settings_file_path(),
        PathBuf::from(r"D:\2 джарвис  по  исходу игната  + свои  доработчки\исходы джарвиса\раст дж\jarvis_settings.json"),
    ];

    for sp in &target_paths {
        let mut map: serde_json::Map<String, serde_json::Value> = if sp.exists() {
            fs::read_to_string(sp)
                .ok()
                .and_then(|s| serde_json::from_str(&s).ok())
                .unwrap_or_default()
        } else {
            serde_json::Map::new()
        };

        map.insert("screenshot_path".to_string(), serde_json::Value::String(clean.clone()));
        if let Ok(json_str) = serde_json::to_string_pretty(&map) {
            let _ = fs::write(sp, json_str);
            println!("[JARVIS SETTINGS] Saved Screenshot path to {:?}", sp);
        }
    }

    if let Ok(mut lock) = SCREENSHOT_PATH.lock() {
        *lock = Some(clean);
    }
}

// ===== ЧАСОВОЙ ПОЯС (сохраняется в jarvis_settings.json, а не в localStorage WebView) =====
fn load_timezone_from_disk() -> Option<(String, String)> {
    let candidate_paths = [
        get_settings_file_path(),
        PathBuf::from(r"D:\2 джарвис  по  исходу игната  + свои  доработчки\исходы джарвиса\раст дж\jarvis_settings.json"),
    ];
    for sp in &candidate_paths {
        if let Ok(content) = fs::read_to_string(sp) {
            if let Ok(val) = serde_json::from_str::<serde_json::Value>(&content) {
                let tz = val.get("timezone").and_then(|v| v.as_str()).unwrap_or("").trim().to_string();
                if !tz.is_empty() {
                    let name = val
                        .get("timezone_name")
                        .and_then(|v| v.as_str())
                        .unwrap_or("")
                        .trim()
                        .to_string();
                    return Some((tz, name));
                }
            }
        }
    }
    None
}

fn save_timezone_to_disk(tz: &str, name: &str) {
    let target_paths = [
        get_settings_file_path(),
        PathBuf::from(r"D:\2 джарвис  по  исходу игната  + свои  доработчки\исходы джарвиса\раст дж\jarvis_settings.json"),
    ];
    for sp in &target_paths {
        let mut map: serde_json::Map<String, serde_json::Value> = if sp.exists() {
            fs::read_to_string(sp)
                .ok()
                .and_then(|s| serde_json::from_str(&s).ok())
                .unwrap_or_default()
        } else {
            serde_json::Map::new()
        };
        map.insert("timezone".to_string(), serde_json::Value::String(tz.trim().to_string()));
        map.insert("timezone_name".to_string(), serde_json::Value::String(name.trim().to_string()));
        if let Ok(json_str) = serde_json::to_string_pretty(&map) {
            let _ = fs::write(sp, json_str);
            println!("[JARVIS SETTINGS] Saved timezone '{}' ({}) to {:?}", tz, name, sp);
        }
    }
}

fn timezone_ui_js() -> String {
    match load_timezone_from_disk() {
        Some((tz, name)) => format!(
            "if (window.onTimezoneLoaded) window.onTimezoneLoaded({}, {});",
            serde_json::to_string(&tz).unwrap_or_default(),
            serde_json::to_string(&name).unwrap_or_default()
        ),
        None => "if (window.onTimezoneLoaded) window.onTimezoneLoaded(null, null);".to_string(),
    }
}

#[repr(C)]
struct BitmapInfoHeader {
    bi_size: u32,
    bi_width: i32,
    bi_height: i32,
    bi_planes: u16,
    bi_bit_count: u16,
    bi_compression: u32,
    bi_size_image: u32,
    bi_x_pels_per_meter: i32,
    bi_y_pels_per_meter: i32,
    bi_clr_used: u32,
    bi_clr_important: u32,
}

#[link(name = "user32")]
extern "system" {
    fn GetDesktopWindow() -> isize;
    fn GetWindowDC(hwnd: isize) -> isize;
    fn ReleaseDC(hwnd: isize, hdc: isize) -> i32;
    fn GetSystemMetrics(index: i32) -> i32;
    fn OpenClipboard(hwnd: isize) -> i32;
    fn EmptyClipboard() -> i32;
    fn SetClipboardData(format: u32, hmem: isize) -> isize;
    fn CloseClipboard() -> i32;
    fn EndTask(hwnd: HWND, f_shut_down: BOOL, f_force: BOOL) -> BOOL;
}

#[link(name = "gdi32")]
extern "system" {
    fn CreateCompatibleDC(hdc: isize) -> isize;
    fn CreateCompatibleBitmap(hdc: isize, cx: i32, cy: i32) -> isize;
    fn SelectObject(hdc: isize, h: isize) -> isize;
    fn BitBlt(hdc: isize, x: i32, y: i32, cx: i32, cy: i32, hdc_src: isize, x1: i32, y1: i32, rop: u32) -> i32;
    fn GetDIBits(hdc: isize, hbm: isize, start: u32, c_lines: u32, lpv_bits: *mut u8, lpbmi: *mut BitmapInfoHeader, usage: u32) -> i32;
    fn DeleteDC(hdc: isize) -> i32;
    fn DeleteObject(ho: isize) -> i32;
}

fn png_crc32(chunk_type: &[u8; 4], data: &[u8]) -> u32 {
    let mut crc: u32 = 0xFFFF_FFFF;
    for &b in chunk_type.iter().chain(data.iter()) {
        crc ^= b as u32;
        for _ in 0..8 {
            if crc & 1 != 0 {
                crc = (crc >> 1) ^ 0xEDB8_8320;
            } else {
                crc >>= 1;
            }
        }
    }
    !crc
}

fn write_png_chunk(out: &mut Vec<u8>, chunk_type: &[u8; 4], data: &[u8]) {
    out.extend_from_slice(&(data.len() as u32).to_be_bytes());
    out.extend_from_slice(chunk_type);
    out.extend_from_slice(data);
    out.extend_from_slice(&png_crc32(chunk_type, data).to_be_bytes());
}

fn encode_bgra_to_png(bgra: &[u8], width: usize, height: usize) -> Vec<u8> {
    let mut raw_scanlines = Vec::with_capacity(height * (1 + width * 3));
    for y in 0..height {
        raw_scanlines.push(0u8); // filter type 0 (None)
        let row = &bgra[y * width * 4..(y + 1) * width * 4];
        for px in row.chunks_exact(4) {
            raw_scanlines.push(px[2]); // R
            raw_scanlines.push(px[1]); // G
            raw_scanlines.push(px[0]); // B
        }
    }

    let mut zlib = Vec::with_capacity(raw_scanlines.len() + (raw_scanlines.len() / 65535 + 2) * 5 + 6);
    zlib.push(0x78);
    zlib.push(0x01);

    let chunks: Vec<&[u8]> = raw_scanlines.chunks(65535).collect();
    for (i, chunk) in chunks.iter().enumerate() {
        let is_last = i + 1 == chunks.len();
        zlib.push(if is_last { 0x01 } else { 0x00 });
        let len = chunk.len() as u16;
        zlib.extend_from_slice(&len.to_le_bytes());
        zlib.extend_from_slice(&(!len).to_le_bytes());
        zlib.extend_from_slice(chunk);
    }

    // Adler-32 checksum
    let mut s1: u32 = 1;
    let mut s2: u32 = 0;
    for block in raw_scanlines.chunks(5552) {
        for &b in block {
            s1 += b as u32;
            s2 += s1;
        }
        s1 %= 65521;
        s2 %= 65521;
    }
    let adler = (s2 << 16) | s1;
    zlib.extend_from_slice(&adler.to_be_bytes());

    let mut png = Vec::with_capacity(zlib.len() + 64);
    png.extend_from_slice(b"\x89PNG\r\n\x1a\n");

    let mut ihdr = [0u8; 13];
    ihdr[0..4].copy_from_slice(&(width as u32).to_be_bytes());
    ihdr[4..8].copy_from_slice(&(height as u32).to_be_bytes());
    ihdr[8] = 8; // 8-bit depth
    ihdr[9] = 2; // RGB color type
    write_png_chunk(&mut png, b"IHDR", &ihdr);
    write_png_chunk(&mut png, b"IDAT", &zlib);
    write_png_chunk(&mut png, b"IEND", &[]);
    png
}

fn format_timestamp_filename() -> String {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() + 2 * 3600) // UTC+2 local offset
        .unwrap_or(0);
    let s = secs % 60;
    let m = (secs / 60) % 60;
    let h = (secs / 3600) % 24;
    let days = (secs / 86400) as i64;
    // Civil date from days since 1970-01-01
    let z = days + 719468;
    let era = if z >= 0 { z } else { z - 146096 } / 146097;
    let doe = (z - era * 146097) as u32;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let mo = if mp < 10 { mp + 3 } else { mp - 9 };
    let yr = if mo <= 2 { y + 1 } else { y };
    format!("Screenshot_{:04}-{:02}-{:02}_{:02}-{:02}-{:02}", yr, mo, d, h, m, s)
}

fn resolve_screenshot_target_file() -> PathBuf {
    let configured = {
        if let Ok(lock) = SCREENSHOT_PATH.lock() {
            lock.clone().unwrap_or_else(load_screenshot_path_from_disk)
        } else {
            load_screenshot_path_from_disk()
        }
    };
    let clean = clean_path_str(&configured);
    let base_path = if clean.is_empty() {
        PathBuf::from(get_default_screenshot_path())
    } else {
        PathBuf::from(&clean)
    };

    let lower = clean.to_lowercase();
    if lower.ends_with(".png") || lower.ends_with(".bmp") || lower.ends_with(".jpg") || lower.ends_with(".jpeg") {
        if let Some(parent) = base_path.parent() {
            let _ = fs::create_dir_all(parent);
            if !base_path.exists() {
                return base_path;
            }
            let stem = base_path.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_else(|| "Screenshot".to_string());
            return parent.join(format!("{}_{}.png", stem, format_timestamp_filename()));
        }
    }

    let _ = fs::create_dir_all(&base_path);
    let stamp = format_timestamp_filename();
    let candidate = base_path.join(format!("{}.png", stamp));
    if !candidate.exists() {
        return candidate;
    }
    for idx in 2..1000 {
        let alt = base_path.join(format!("{}_{}.png", stamp, idx));
        if !alt.exists() {
            return alt;
        }
    }
    candidate
}

fn capture_and_save_screenshot() {
    let target_file = resolve_screenshot_target_file();
    unsafe {
        let mut x = GetSystemMetrics(76); // SM_XVIRTUALSCREEN
        let mut y = GetSystemMetrics(77); // SM_YVIRTUALSCREEN
        let mut w = GetSystemMetrics(78); // SM_CXVIRTUALSCREEN
        let mut h = GetSystemMetrics(79); // SM_CYVIRTUALSCREEN
        if w <= 0 || h <= 0 {
            x = 0;
            y = 0;
            w = GetSystemMetrics(0);
            h = GetSystemMetrics(1);
        }
        if w <= 0 || h <= 0 {
            return;
        }

        let desk = GetDesktopWindow();
        let hdc_src = GetWindowDC(desk);
        if hdc_src == 0 {
            return;
        }
        let hdc_mem = CreateCompatibleDC(hdc_src);
        let hbm = CreateCompatibleBitmap(hdc_src, w, h);
        if hbm == 0 {
            DeleteDC(hdc_mem);
            ReleaseDC(desk, hdc_src);
            return;
        }

        let h_old = SelectObject(hdc_mem, hbm);
        // SRCCOPY (0x00CC0020) | CAPTUREBLT (0x40000000)
        let _ = BitBlt(hdc_mem, 0, 0, w, h, hdc_src, x, y, 0x00CC0020 | 0x40000000);
        SelectObject(hdc_mem, h_old);

        let mut bmi = BitmapInfoHeader {
            bi_size: std::mem::size_of::<BitmapInfoHeader>() as u32,
            bi_width: w,
            bi_height: -h, // top-down DIB
            bi_planes: 1,
            bi_bit_count: 32,
            bi_compression: 0, // BI_RGB
            bi_size_image: 0,
            bi_x_pels_per_meter: 0,
            bi_y_pels_per_meter: 0,
            bi_clr_used: 0,
            bi_clr_important: 0,
        };

        let mut bgra = vec![0u8; (w as usize) * (h as usize) * 4];
        let lines = GetDIBits(
            hdc_mem,
            hbm,
            0,
            h as u32,
            bgra.as_mut_ptr(),
            &mut bmi,
            0, // DIB_RGB_COLORS
        );

        DeleteDC(hdc_mem);
        ReleaseDC(desk, hdc_src);

        // Also copy bitmap to Windows Clipboard (CF_BITMAP = 2)
        if OpenClipboard(0) != 0 {
            EmptyClipboard();
            if SetClipboardData(2, hbm) == 0 {
                DeleteObject(hbm);
            }
            CloseClipboard();
        } else {
            DeleteObject(hbm);
        }

        if lines > 0 {
            let png_bytes = encode_bgra_to_png(&bgra, w as usize, h as usize);
            if let Err(e) = fs::write(&target_file, &png_bytes) {
                println!("[JARVIS SCREENSHOT] Failed to save screenshot to {:?}: {}", target_file, e);
            } else {
                let saved_str = target_file.to_string_lossy().to_string();
                println!("[JARVIS SCREENSHOT] Saved screenshot ({}x{}) to '{}'", w, h, saved_str);
                let js = format!(
                    "if (window.onScreenshotSaved) window.onScreenshotSaved({});",
                    serde_json::to_string(&saved_str).unwrap_or_default()
                );
                send_ui_js(js);
            }
        }
    }
}

// Native Win32 Shell execution (ZERO terminal / console popups!)
fn shell_open(target: &str) {
    let wide_target: Vec<u16> = target.encode_utf16().chain(std::iter::once(0)).collect();
    unsafe {
        let _ = ShellExecuteW(
            None,
            w!("open"),
            PCWSTR(wide_target.as_ptr()),
            PCWSTR::null(),
            PCWSTR::null(),
            SW_SHOWNORMAL,
        );
    }
}

// Dedicated direct Google Chrome launcher - opens exclusively Google without Edge/MSN interference
fn open_google_chrome(url: &str) {
    let candidate_paths = [
        r"C:\Program Files\Google\Chrome\Application\chrome.exe",
        r"C:\Program Files (x86)\Google\Chrome\Application\chrome.exe",
    ];

    let mut launched = false;
    for path in &candidate_paths {
        if Path::new(path).exists() {
            println!("[JARVIS GOOGLE] Launching Google Chrome directly: '{}' -> {}", path, url);
            if Command::new(path).arg(url).spawn().is_ok() {
                launched = true;
                break;
            }
        }
    }

    if !launched {
        if let Ok(localappdata) = std::env::var("LOCALAPPDATA") {
            let user_chrome = format!(r"{}\Google\Chrome\Application\chrome.exe", localappdata);
            if Path::new(&user_chrome).exists() {
                println!("[JARVIS GOOGLE] Launching user Google Chrome: '{}' -> {}", user_chrome, url);
                if Command::new(&user_chrome).arg(url).spawn().is_ok() {
                    launched = true;
                }
            }
        }
    }

    if !launched {
        if Command::new("chrome.exe").arg(url).spawn().is_err() {
            println!("[JARVIS GOOGLE] Falling back to system shell_open for: {}", url);
            shell_open(url);
        }
    }
}

fn press_key_combo(modifier: u8, key: u8) {
    unsafe {
        keybd_event(modifier, 0, Default::default(), 0);
        std::thread::sleep(std::time::Duration::from_millis(8));
        keybd_event(key, 0, Default::default(), 0);
        std::thread::sleep(std::time::Duration::from_millis(8));
        keybd_event(key, 0, KEYEVENTF_KEYUP, 0);
        std::thread::sleep(std::time::Duration::from_millis(5));
        keybd_event(modifier, 0, KEYEVENTF_KEYUP, 0);
    }
}

#[allow(dead_code)]
fn toggle_desktop() {
    unsafe {
        keybd_event(VK_LWIN.0 as u8, 0, Default::default(), 0);
        keybd_event(0x44, 0, Default::default(), 0);
        std::thread::sleep(std::time::Duration::from_millis(10));
        keybd_event(0x44, 0, KEYEVENTF_KEYUP, 0);
        keybd_event(VK_LWIN.0 as u8, 0, KEYEVENTF_KEYUP, 0);
    }
}

unsafe extern "system" fn enum_win_minimize_proc(hwnd: HWND, lparam: LPARAM) -> BOOL {
    let context = &*(lparam.0 as *const (u32, HWND));
    let (target_pid, target_hwnd) = *context;
    if hwnd == target_hwnd || !IsWindowVisible(hwnd).as_bool() || IsIconic(hwnd).as_bool() {
        return BOOL(1);
    }
    let mut pid = 0u32;
    GetWindowThreadProcessId(hwnd, Some(&mut pid));
    if pid == target_pid || pid == 0 {
        return BOOL(1);
    }
    let ex_style = GetWindowLongW(hwnd, GWL_EXSTYLE) as u32;
    if ex_style & WS_EX_TOOLWINDOW.0 != 0 {
        return BOOL(1);
    }
    let title_len = GetWindowTextLengthW(hwnd);
    if title_len == 0 {
        return BOOL(1);
    }
    let mut buf = vec![0u16; (title_len + 1) as usize];
    GetWindowTextW(hwnd, &mut buf);
    let title = String::from_utf16_lossy(&buf);
    if title.starts_with("Program Manager") || title.starts_with("Windows Shell") || title.starts_with("Windows Input") {
        return BOOL(1);
    }

    let _ = ShowWindow(hwnd, SW_MINIMIZE);
    BOOL(1)
}

fn minimize_all_windows_except_jarvis() {
    println!("[JARVIS CORE] Minimizing all windows except JARVIS...");
    unsafe {
        let jarvis_hwnd = FindWindowW(None, w!("JARVIS ASSISTANT // N.E.X.U.S RUST EDITION")).ok();
        let target_hwnd = jarvis_hwnd.unwrap_or_default();
        let current_pid = std::process::id();

        let context = (current_pid, target_hwnd);
        let _ = EnumWindows(Some(enum_win_minimize_proc), LPARAM(&context as *const _ as isize));

        if let Some(hwnd) = jarvis_hwnd {
            let _ = ShowWindow(hwnd, SW_SHOWNORMAL);
            let _ = BringWindowToTop(hwnd);
            let _ = SetForegroundWindow(hwnd);
        }
    }
}

unsafe extern "system" fn enum_win_close_proc(hwnd: HWND, lparam: LPARAM) -> BOOL {
    let context = &*(lparam.0 as *const (u32, HWND));
    let (target_pid, target_hwnd) = *context;
    if hwnd == target_hwnd || is_window_cloaked(hwnd) {
        return BOOL(1);
    }
    // Only close visible or iconic (open in taskbar) windows
    if !IsWindowVisible(hwnd).as_bool() && !IsIconic(hwnd).as_bool() {
        return BOOL(1);
    }
    let mut pid = 0u32;
    GetWindowThreadProcessId(hwnd, Some(&mut pid));
    if pid == target_pid || pid == 0 {
        return BOOL(1);
    }
    if is_system_shell_window(hwnd) {
        return BOOL(1);
    }
    let ex_style = GetWindowLongW(hwnd, GWL_EXSTYLE) as u32;
    let title = get_window_title_str(hwnd);
    if (ex_style & WS_EX_TOOLWINDOW.0 != 0) && title.is_empty() {
        return BOOL(1);
    }

    println!("[JARVIS CLOSE ALL] Closing window: '{}' (PID: {})", title, pid);
    let _ = PostMessageW(hwnd, WM_SYSCOMMAND, WPARAM(0xF060), LPARAM(0));
    let _ = PostMessageW(hwnd, WM_CLOSE, WPARAM(0), LPARAM(0));
    BOOL(1)
}

fn close_all_windows_except_jarvis() {
    println!("[JARVIS CORE] Closing all working windows and apps...");
    unsafe {
        let jarvis_hwnd = FindWindowW(None, w!("JARVIS ASSISTANT // N.E.X.U.S RUST EDITION")).ok();
        let target_hwnd = jarvis_hwnd.unwrap_or_default();
        let current_pid = std::process::id();

        let context = (current_pid, target_hwnd);
        let _ = EnumWindows(Some(enum_win_close_proc), LPARAM(&context as *const _ as isize));

        // Ensure JARVIS is active and focused on the desktop
        if let Some(hwnd) = jarvis_hwnd {
            let _ = ShowWindow(hwnd, SW_SHOWNORMAL);
            let _ = BringWindowToTop(hwnd);
            let _ = SetForegroundWindow(hwnd);
        }
    }
}


// Окно "спрятано" системой (фоновые приложения Windows: Параметры, Store, Калькулятор
// и т.п. числятся видимыми, но на экране их нет)
fn is_window_cloaked(hwnd: HWND) -> bool {
    use windows::Win32::Graphics::Dwm::{DwmGetWindowAttribute, DWMWA_CLOAKED};
    let mut cloaked: u32 = 0;
    unsafe {
        DwmGetWindowAttribute(
            hwnd,
            DWMWA_CLOAKED,
            &mut cloaked as *mut u32 as *mut _,
            std::mem::size_of::<u32>() as u32,
        )
        .is_ok()
            && cloaked != 0
    }
}

// Последнее окно пользователя (не Джарвис), которое было активным.
// Нужно, когда в момент команды активен сам Джарвис.
static LAST_USER_WINDOW: Mutex<isize> = Mutex::new(0);

fn get_window_class_name(hwnd: HWND) -> String {
    use windows::Win32::UI::WindowsAndMessaging::GetClassNameW;
    unsafe {
        let mut cls = [0u16; 256];
        let n = GetClassNameW(hwnd, &mut cls);
        if n > 0 {
            String::from_utf16_lossy(&cls[..n as usize])
        } else {
            String::new()
        }
    }
}

fn get_window_title_str(hwnd: HWND) -> String {
    unsafe {
        let title_len = GetWindowTextLengthW(hwnd);
        if title_len <= 0 {
            return String::new();
        }
        let mut buf = vec![0u16; (title_len + 1) as usize];
        let n = GetWindowTextW(hwnd, &mut buf);
        if n > 0 {
            String::from_utf16_lossy(&buf[..n as usize]).trim_matches('\0').to_string()
        } else {
            String::new()
        }
    }
}

fn get_process_image_path(pid: u32) -> String {
    use windows::core::PWSTR;
    use windows::Win32::Foundation::CloseHandle;
    use windows::Win32::System::Threading::{
        OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
    };
    if pid == 0 {
        return String::new();
    }
    unsafe {
        if let Ok(hproc) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) {
            let mut buf = [0u16; 512];
            let mut size = buf.len() as u32;
            let ok = QueryFullProcessImageNameW(hproc, PROCESS_NAME_WIN32, PWSTR(buf.as_mut_ptr()), &mut size).is_ok();
            let _ = CloseHandle(hproc);
            if ok && size > 0 {
                return String::from_utf16_lossy(&buf[..size as usize]).to_lowercase();
            }
        }
    }
    String::new()
}

fn is_system_shell_window(hwnd: HWND) -> bool {
    let cls = get_window_class_name(hwnd);
    if matches!(
        cls.as_str(),
        "Progman"
            | "WorkerW"
            | "Shell_TrayWnd"
            | "Shell_SecondaryTrayWnd"
            | "NotifyIconOverflowWindow"
            | "TopLevelWindowForOverflowXamlIsland"
            | "XamlExplorerHostIslandWindow"
            | "DummyDWMListenerWindow"
            | "EdgeUiInputTopWndClass"
            | "NativeHWNDHost"
            | "IME"
            | "MSCTFIME UI"
    ) {
        return true;
    }
    let title = get_window_title_str(hwnd);
    if title == "Program Manager"
        || title.starts_with("Windows Shell Experience Host")
        || title.starts_with("Windows Input Experience")
        || (cls == "Windows.UI.Core.CoreWindow"
            && (title == "Поиск" || title == "Search" || title == "Пуск" || title == "Start"))
    {
        return true;
    }

    let mut pid = 0u32;
    unsafe {
        GetWindowThreadProcessId(hwnd, Some(&mut pid));
    }
    let img = get_process_image_path(pid);
    if !img.is_empty() {
        let excluded_procs = [
            "livelywallpaper",
            "\\lively.exe",
            "\\lively.watchdog.exe",
            "\\wallpaper32.exe",
            "\\wallpaper64.exe",
            "\\rainmeter.exe",
            "\\filee.exe",
            "\\textinputhost.exe",
            "\\searchhost.exe",
            "\\startmenuexperiencehost.exe",
            "\\shellexperiencehost.exe",
            "\\widgetboard.exe",
            "\\widgets.exe",
            "\\crossdeviceresume.exe",
            "\\phoneexperiencehost.exe",
            "\\gamebar.exe",
            "\\gamebarftserver.exe",
            "\\smartscreen.exe",
            "\\securityhealthsystray.exe",
        ];
        if excluded_procs.iter().any(|p| img.contains(p)) {
            return true;
        }
    }
    false
}

fn resolve_root_window(hwnd: HWND) -> HWND {
    use windows::Win32::UI::WindowsAndMessaging::{GetAncestor, GA_ROOT};
    unsafe {
        if hwnd.is_invalid() {
            return hwnd;
        }
        let root = GetAncestor(hwnd, GA_ROOT);
        if !root.is_invalid() {
            root
        } else {
            hwnd
        }
    }
}

fn start_foreground_tracker() {
    std::thread::spawn(|| loop {
        unsafe {
            let jarvis = FindWindowW(None, w!("JARVIS ASSISTANT // N.E.X.U.S RUST EDITION")).unwrap_or_default();
            let fg = resolve_root_window(GetForegroundWindow());
            if !fg.is_invalid() && is_valid_app_window(fg, jarvis, std::process::id()) {
                if let Ok(mut lock) = LAST_USER_WINDOW.lock() {
                    *lock = fg.0 as isize;
                }
            }
        }
        std::thread::sleep(std::time::Duration::from_millis(120));
    });
}

fn is_valid_app_window(hwnd: HWND, jarvis_hwnd: HWND, current_pid: u32) -> bool {
    use windows::Win32::Foundation::RECT;
    use windows::Win32::UI::WindowsAndMessaging::{GetWindowRect, WS_EX_APPWINDOW, WS_EX_NOACTIVATE};
    unsafe {
        if hwnd.is_invalid() || hwnd == jarvis_hwnd || !IsWindowVisible(hwnd).as_bool() || is_window_cloaked(hwnd) {
            return false;
        }
        let mut pid = 0u32;
        GetWindowThreadProcessId(hwnd, Some(&mut pid));
        if pid == current_pid || pid == 0 {
            return false;
        }
        if is_system_shell_window(hwnd) {
            return false;
        }
        let ex_style = GetWindowLongW(hwnd, GWL_EXSTYLE) as u32;
        if (ex_style & WS_EX_NOACTIVATE.0) != 0 {
            return false;
        }
        if (ex_style & WS_EX_TOOLWINDOW.0) != 0 && (ex_style & WS_EX_APPWINDOW.0) == 0 {
            return false;
        }
        if !IsIconic(hwnd).as_bool() {
            let mut r = RECT::default();
            if GetWindowRect(hwnd, &mut r).is_ok() {
                if (r.right - r.left) < 40 || (r.bottom - r.top) < 40 {
                    return false;
                }
            }
        }
        let title_len = GetWindowTextLengthW(hwnd);
        if title_len == 0 {
            let cls = get_window_class_name(hwnd);
            if cls != "#32770" && cls != "CabinetWClass" && cls != "ExploreWClass" {
                return false;
            }
        }
        true
    }
}

fn find_active_target_window() -> Option<HWND> {
    unsafe {
        let jarvis_hwnd = FindWindowW(None, w!("JARVIS ASSISTANT // N.E.X.U.S RUST EDITION")).unwrap_or_default();
        let current_pid = std::process::id();

        // 1. Check current foreground window first
        let fg = resolve_root_window(GetForegroundWindow());
        if !fg.is_invalid() && is_valid_app_window(fg, jarvis_hwnd, current_pid) {
            return Some(fg);
        }

        // 1b. Активен Джарвис - берём окно, в котором пользователь был только что
        let last = LAST_USER_WINDOW.lock().map(|l| *l).unwrap_or(0);
        if last != 0 {
            let h = resolve_root_window(HWND(last as _));
            if windows::Win32::UI::WindowsAndMessaging::IsWindow(h).as_bool()
                && !IsIconic(h).as_bool()
                && is_valid_app_window(h, jarvis_hwnd, current_pid)
            {
                return Some(h);
            }
        }

        // 2. Iterate top-level visible non-minimized windows in Z-order
        struct EnumData {
            jarvis_hwnd: HWND,
            current_pid: u32,
            allow_iconic: bool,
            found: Option<HWND>,
        }

        unsafe extern "system" fn find_topmost_proc(hwnd: HWND, lparam: LPARAM) -> BOOL {
            let data = &mut *(lparam.0 as *mut EnumData);
            if !data.allow_iconic && IsIconic(hwnd).as_bool() {
                return BOOL(1);
            }
            if is_valid_app_window(hwnd, data.jarvis_hwnd, data.current_pid) {
                data.found = Some(hwnd);
                return BOOL(0); // Stop enumeration on the first (topmost) active app window
            }
            BOOL(1)
        }

        let mut data = EnumData {
            jarvis_hwnd,
            current_pid,
            allow_iconic: false,
            found: None,
        };
        let _ = EnumWindows(Some(find_topmost_proc), LPARAM(&mut data as *mut _ as isize));
        if data.found.is_some() {
            return data.found;
        }

        // 3. Fallback: if all open windows are minimized to taskbar, close the most recent/topmost minimized window
        if last != 0 {
            let h = resolve_root_window(HWND(last as _));
            if windows::Win32::UI::WindowsAndMessaging::IsWindow(h).as_bool()
                && is_valid_app_window(h, jarvis_hwnd, current_pid)
            {
                return Some(h);
            }
        }
        data.allow_iconic = true;
        let _ = EnumWindows(Some(find_topmost_proc), LPARAM(&mut data as *mut _ as isize));
        data.found
    }
}

fn is_target_still_open(target: HWND) -> bool {
    unsafe {
        windows::Win32::UI::WindowsAndMessaging::IsWindow(target).as_bool()
            && IsWindowVisible(target).as_bool()
            && !is_window_cloaked(target)
    }
}

fn wait_for_window_close(target: HWND, timeout_ms: u64) -> bool {
    let mut waited = 0u64;
    while waited < timeout_ms {
        if !is_target_still_open(target) {
            return true;
        }
        std::thread::sleep(std::time::Duration::from_millis(12));
        waited += 12;
    }
    !is_target_still_open(target)
}

fn find_real_window_pid(target: HWND) -> u32 {
    use windows::Win32::UI::WindowsAndMessaging::EnumChildWindows;
    unsafe {
        let mut root_pid = 0u32;
        GetWindowThreadProcessId(target, Some(&mut root_pid));
        let cls = get_window_class_name(target);
        if cls == "ApplicationFrameWindow" {
            struct ChildPidData {
                root_pid: u32,
                child_pid: u32,
            }
            unsafe extern "system" fn enum_child_proc(hwnd: HWND, lparam: LPARAM) -> BOOL {
                let d = &mut *(lparam.0 as *mut ChildPidData);
                let mut pid = 0u32;
                GetWindowThreadProcessId(hwnd, Some(&mut pid));
                if pid != 0 && pid != d.root_pid {
                    d.child_pid = pid;
                    return BOOL(0);
                }
                BOOL(1)
            }
            let mut d = ChildPidData { root_pid, child_pid: 0 };
            let _ = EnumChildWindows(target, Some(enum_child_proc), LPARAM(&mut d as *mut _ as isize));
            if d.child_pid != 0 {
                return d.child_pid;
            }
        }
        root_pid
    }
}

fn close_active_window() {
    println!("[JARVIS CORE] Closing active application window...");
    unsafe {
        // If the Windows Shutdown dialog was mistakenly opened earlier, close it immediately!
        let shutdown_titles = [
            w!("Завершення роботи Windows"),
            w!("Завершение работы Windows"),
            w!("Shut Down Windows"),
        ];
        for title in &shutdown_titles {
            if let Ok(sd_hwnd) = FindWindowW(None, *title) {
                if !sd_hwnd.is_invalid() {
                    let _ = PostMessageW(sd_hwnd, WM_CLOSE, WPARAM(0), LPARAM(0));
                }
            }
        }
    }

    if let Some(target) = find_active_target_window() {
        // Clear LAST_USER_WINDOW so subsequent "закрой окно" commands move to the next open window
        if let Ok(mut lock) = LAST_USER_WINDOW.lock() {
            if *lock == target.0 as isize {
                *lock = 0;
            }
        }

        let title = get_window_title_str(target);
        let cls = get_window_class_name(target);
        let pid = find_real_window_pid(target);
        println!(
            "[JARVIS CORE] Closing target window: title='{}' class='{}' pid={}",
            title, cls, pid
        );

        unsafe {
            // Stage 1: Send both SC_CLOSE (0xF060) and WM_CLOSE
            let _ = PostMessageW(target, WM_SYSCOMMAND, WPARAM(0xF060), LPARAM(0));
            let _ = PostMessageW(target, WM_CLOSE, WPARAM(0), LPARAM(0));
        }

        if wait_for_window_close(target, 90) {
            println!("[JARVIS CORE] Window closed cleanly via WM_SYSCOMMAND/WM_CLOSE.");
            return;
        }

        // Stage 2: If window is still open and not blocked by a modal 'Save changes?' dialog, send Alt+F4
        unsafe {
            if is_target_still_open(target)
                && windows::Win32::UI::Input::KeyboardAndMouse::IsWindowEnabled(target).as_bool()
            {
                println!("[JARVIS CORE] Window still open, sending Alt+F4...");
                force_foreground(target);
                press_key_combo(VK_MENU.0 as u8, VK_F4.0 as u8);
            }
        }

        if wait_for_window_close(target, 90) {
            println!("[JARVIS CORE] Window closed via Alt+F4.");
            return;
        }

        // Stage 3: EndTask + Process termination for stubborn or elevated windows
        unsafe {
            if is_target_still_open(target)
                && windows::Win32::UI::Input::KeyboardAndMouse::IsWindowEnabled(target).as_bool()
            {
                println!("[JARVIS CORE] Window ignored WM_CLOSE & Alt+F4, calling EndTask...");
                let _ = EndTask(target, BOOL(0), BOOL(1));
                if wait_for_window_close(target, 70) {
                    return;
                }

                // Never kill explorer.exe shell process when closing a folder
                let is_explorer_folder = cls == "CabinetWClass" || cls == "ExploreWClass";
                if !is_explorer_folder && pid != 0 && pid != std::process::id() {
                    println!("[JARVIS CORE] Force terminating stubborn window PID {}...", pid);
                    let killed = Command::new("taskkill.exe")
                        .creation_flags(CREATE_NO_WINDOW)
                        .args(["/F", "/PID", &pid.to_string()])
                        .status()
                        .map(|s| s.success())
                        .unwrap_or(false);
                    if !killed && is_target_still_open(target) {
                        use windows::Win32::UI::WindowsAndMessaging::SW_HIDE;
                        let args_wide: Vec<u16> = format!("/F /PID {}", pid).encode_utf16().chain(std::iter::once(0)).collect();
                        let _ = ShellExecuteW(
                            None,
                            w!("runas"),
                            w!("taskkill.exe"),
                            PCWSTR(args_wide.as_ptr()),
                            PCWSTR::null(),
                            SW_HIDE,
                        );
                    }
                }
            }
        }
    } else {
        println!("[JARVIS CORE] No active third-party window found to close.");
    }
}

fn press_single_key(key: u8, repeat: usize) {
    unsafe {
        for _ in 0..repeat {
            keybd_event(key, 0, Default::default(), 0);
            std::thread::sleep(std::time::Duration::from_millis(6));
            keybd_event(key, 0, KEYEVENTF_KEYUP, 0);
            std::thread::sleep(std::time::Duration::from_millis(6));
        }
    }
}

/* ==========================================================
   ВИДЕО: ПАУЗА / ПРОДОЛЖИТЬ / ПОЛНЫЙ ЭКРАН
   Пауза и продолжение идут через системный медиа-центр Windows
   (System Media Transport Controls): его используют Chrome, Edge,
   Firefox, Opera, Яндекс.Браузер и плееры для ЛЮБОГО сайта с видео
   или аудио. Поэтому "пауза" всегда ставит на паузу, а "продолжить"
   всегда продолжает (не переключает туда-обратно).
   Если медиа-центр недоступен - запасной вариант: медиа-клавиша Play/Pause.
   ========================================================== */
fn media_sessions_control(want_play: bool) -> Result<bool, windows::core::Error> {
    use windows::Media::Control::{
        GlobalSystemMediaTransportControlsSessionManager as Manager,
        GlobalSystemMediaTransportControlsSessionPlaybackStatus as Status,
    };

    let manager = Manager::RequestAsync()?.get()?;
    let sessions = manager.GetSessions()?;
    let count = sessions.Size()?;
    let mut acted = false;

            if ! want_play {
                // ПАУЗА: ставим на паузу всё, что сейчас реально играет
                for i in 0..count {
                    let session = sessions.GetAt(i)?;
                    let status = session.GetPlaybackInfo()?.PlaybackStatus()?;
                    if status == Status::Playing {
                        if session.TryPauseAsync()?.get().unwrap_or(false) {
                            acted = true;
                        }
                    }
                }
                return Ok(acted);
            }

    // ПРОДОЛЖИТЬ: если что-то уже играет - ничего не трогаем
    for i in 0..count {
        let session = sessions.GetAt(i)?;
        if session.GetPlaybackInfo()?.PlaybackStatus()? == Status::Playing {
            println!("[JARVIS MEDIA] Media is already playing.");
            return Ok(true);
        }
    }

    // Сначала текущая (последняя активная) сессия Windows
    if let Ok(current) = manager.GetCurrentSession() {
        if current.GetPlaybackInfo()?.PlaybackStatus()? == Status::Paused {
            if current.TryPlayAsync()?.get().unwrap_or(false) {
                return Ok(true);
            }
        }
    }
    // Иначе - первая сессия на паузе
    for i in 0..count {
        let session = sessions.GetAt(i)?;
        if session.GetPlaybackInfo()?.PlaybackStatus()? == Status::Paused {
            if session.TryPlayAsync()?.get().unwrap_or(false) {
                acted = true;
                break;
            }
        }
    }
    Ok(acted)
}

/* ==========================================================
   ПАУЗА / ПРОДОЛЖИТЬ ИМЕННО В ТЕКУЩЕЙ ВКЛАДКЕ
   Дерево доступности браузера (UI Automation) содержит только
   открытую сейчас вкладку - ищем там видео и кнопку плеера.
   ========================================================== */
struct UiaItem {
    ct: i32,
    name: String,
    rect: windows::Win32::Foundation::RECT,
    is_video: bool,
}

fn uia_scan_page(hwnd: HWND) -> Vec<UiaItem> {
    use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED};
    use windows::Win32::UI::Accessibility::*;
    use windows::Win32::Foundation::RECT;
    use windows::Win32::UI::WindowsAndMessaging::GetWindowRect;

    let mut out = Vec::new();
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let Ok(uia) = CoCreateInstance::<_, IUIAutomation>(&CUIAutomation, None, CLSCTX_INPROC_SERVER) else { return out };
        let Ok(root) = uia.ElementFromHandle(hwnd) else { return out };
        let mut wr = RECT::default();
        let _ = GetWindowRect(hwnd, &mut wr);

        for attempt in 0..2 {
            if attempt > 0 {
                std::thread::sleep(std::time::Duration::from_millis(35));
            }
            let Ok(cache) = uia.CreateCacheRequest() else { continue };
            for prop in [
                UIA_BoundingRectanglePropertyId,
                UIA_ControlTypePropertyId,
                UIA_NamePropertyId,
                UIA_HelpTextPropertyId,
                UIA_LocalizedControlTypePropertyId,
                UIA_AriaRolePropertyId,
            ] {
                let _ = cache.AddProperty(prop);
            }
            let Ok(all) = uia.CreateTrueCondition().and_then(|c| root.FindAllBuildCache(TreeScope_Descendants, &c, &cache)) else { continue };
            let len = all.Length().unwrap_or(0);
            if len < 5 {
                continue;
            }
            let mut has_video = false;
            for i in 0..len {
                let Ok(el) = all.GetElement(i) else { continue };
                let Ok(r) = el.CachedBoundingRectangle() else { continue };
                let w = r.right - r.left;
                let h = r.bottom - r.top;
                let cx = r.left + w / 2;
                let cy = r.top + h / 2;
                if !(w > 8 && h > 8 && cx > wr.left && cx < wr.right && cy > wr.top && cy < wr.bottom) {
                    continue;
                }
                let ct = el.CachedControlType().map(|c| c.0).unwrap_or(0);
                let lct = el.CachedLocalizedControlType().map(|b| b.to_string().to_lowercase()).unwrap_or_default();
                let aria = el.CachedAriaRole().map(|b| b.to_string().to_lowercase()).unwrap_or_default();
                let is_video = lct == "video" || lct == "видео" || lct == "відео" || aria == "video";
                let is_button = ct == UIA_ButtonControlTypeId.0 || ct == UIA_CheckBoxControlTypeId.0 || ct == UIA_ImageControlTypeId.0;
                if !is_video && !is_button {
                    continue;
                }
                has_video |= is_video;
                let name = el.CachedName().map(|b| b.to_string()).unwrap_or_default();
                let help = el.CachedHelpText().map(|b| b.to_string()).unwrap_or_default();
                out.push(UiaItem { ct, name: format!("{} {}", name, help).to_lowercase(), rect: r, is_video });
            }
            if has_video {
                break;
            }
            out.clear();
        }
    }
    out
}

// 1 = кнопка "пауза" (видео играет), 2 = кнопка "смотреть/play" (видео на паузе), 0 = другое
fn classify_play_button(name: &str) -> u8 {
    let bad = ["плейлист", "playlist", "автовоспр", "autoplay", "следующ", "предыдущ", "next", "previous", "позже", "later",
        "скорост", "speed", "субтитр", "настрой", "setting", "громк", "volume", "звук", "mute", "полноэкран", "fullscreen",
        "весь экран", "мини", "mini", "реклам", " ad", "трансл", "cast", "повтор", "replay"];
    if bad.iter().any(|b| name.contains(b)) {
        return 0;
    }
    if name.contains("пауза") || name.contains("pause") || name.contains("приостанов") || name.contains("призупин") {
        return 1;
    }
    if name.contains("смотреть") || name.contains("воспроизв") || name.contains("play") || name.contains("відтвор")
        || name.contains("продолжить") || name.contains("дивитис") || name.contains("запуст")
    {
        return 2;
    }
    0
}

// Снимок области экрана в оттенках серого (уменьшенный) - для проверки, идёт ли видео.
fn capture_gray_region(x: i32, y: i32, w: i32, h: i32) -> Option<Vec<u8>> {
    if w < 16 || h < 16 {
        return None;
    }
    unsafe {
        let desk = GetDesktopWindow();
        let hdc_src = GetWindowDC(desk);
        if hdc_src == 0 {
            return None;
        }
        let hdc_mem = CreateCompatibleDC(hdc_src);
        let hbm = CreateCompatibleBitmap(hdc_src, w, h);
        if hbm == 0 {
            DeleteDC(hdc_mem);
            ReleaseDC(desk, hdc_src);
            return None;
        }
        let h_old = SelectObject(hdc_mem, hbm);
        let _ = BitBlt(hdc_mem, 0, 0, w, h, hdc_src, x, y, 0x00CC0020 | 0x40000000);
        SelectObject(hdc_mem, h_old);
        let mut bmi = BitmapInfoHeader {
            bi_size: std::mem::size_of::<BitmapInfoHeader>() as u32,
            bi_width: w,
            bi_height: -h,
            bi_planes: 1,
            bi_bit_count: 32,
            bi_compression: 0,
            bi_size_image: 0,
            bi_x_pels_per_meter: 0,
            bi_y_pels_per_meter: 0,
            bi_clr_used: 0,
            bi_clr_important: 0,
        };
        let mut bgra = vec![0u8; (w as usize) * (h as usize) * 4];
        let lines = GetDIBits(hdc_mem, hbm, 0, h as u32, bgra.as_mut_ptr(), &mut bmi, 0);
        DeleteDC(hdc_mem);
        DeleteObject(hbm);
        ReleaseDC(desk, hdc_src);
        if lines <= 0 {
            return None;
        }
        // шаг 4 пикселя
        let mut g = Vec::with_capacity(((w / 4) * (h / 4)) as usize);
        let mut yy = 0;
        while yy < h {
            let mut xx = 0;
            while xx < w {
                let i = ((yy * w + xx) * 4) as usize;
                let v = (bgra[i] as u32 + 2 * bgra[i + 1] as u32 + bgra[i + 2] as u32) / 4;
                g.push(v as u8);
                xx += 4;
            }
            yy += 4;
        }
        Some(g)
    }
}

// Some(true) - видео идёт, Some(false) - стоит, None - не удалось определить
fn is_video_region_playing(r: &windows::Win32::Foundation::RECT) -> Option<bool> {
    let w = r.right - r.left;
    let h = r.bottom - r.top;
    // середина видео, без нижней панели управления
    let x = r.left + w / 8;
    let y = r.top + h / 8;
    let cw = w * 3 / 4;
    let ch = h * 5 / 8;
    let first = capture_gray_region(x, y, cw, ch)?;
    let mut all_dark = first.iter().all(|&v| v < 12);
    for _ in 0..2 {
        std::thread::sleep(std::time::Duration::from_millis(45));
        let next = capture_gray_region(x, y, cw, ch)?;
        all_dark &= next.iter().all(|&v| v < 12);
        let changed = first.iter().zip(next.iter()).filter(|(a, b)| (**a as i32 - **b as i32).abs() > 18).count();
        if changed * 1000 > first.len() * 4 {
            return Some(true);
        }
    }
    if all_dark {
        return None; // защищённое видео (DRM) или чёрный кадр - не понять
    }
    Some(false)
}

// true - команда выполнена в текущей вкладке; false - видео в текущей вкладке не найдено
fn current_tab_pause_play(want_play: bool) -> bool {
    let Some(target) = find_active_target_window() else { return false };
    let items = uia_scan_page(target);
    let Some(video) = items
        .iter()
        .filter(|i| i.is_video)
        .max_by_key(|i| ((i.rect.right - i.rect.left) as i64) * ((i.rect.bottom - i.rect.top) as i64))
    else {
        println!("[JARVIS MEDIA] No video in the current tab.");
        return false;
    };
    let vr = video.rect;

    // Кнопка плеера рядом с этим видео (внутри него или в панели под ним)
    let near = |r: &windows::Win32::Foundation::RECT| -> bool {
        let cx = r.left + (r.right - r.left) / 2;
        let cy = r.top + (r.bottom - r.top) / 2;
        cx >= vr.left - 10 && cx <= vr.right + 10 && cy >= vr.top - 10 && cy <= vr.bottom + 110
    };
    let mut pause_btn = None;
    let mut play_btn = None;
    for it in items.iter().filter(|i| !i.is_video && i.ct != 0 && near(&i.rect)) {
        match classify_play_button(&it.name) {
            1 if pause_btn.is_none() => pause_btn = Some(it.rect),
            2 if play_btn.is_none() => play_btn = Some(it.rect),
            _ => {}
        }
    }
    let center = |r: windows::Win32::Foundation::RECT| (r.left + (r.right - r.left) / 2, r.top + (r.bottom - r.top) / 2);

    // Состояние по кнопке плеера ("Пауза" видна => видео играет)
    let playing = if pause_btn.is_some() && play_btn.is_none() {
        Some(true)
    } else if play_btn.is_some() && pause_btn.is_none() {
        Some(false)
    } else {
        is_video_region_playing(&vr)
    };

    let Some(playing) = playing else {
        println!("[JARVIS MEDIA] Can't tell video state in current tab.");
        return false;
    };
    if playing != want_play {
        unsafe {
            if GetForegroundWindow() != target {
                force_foreground(target);
            }
        }
        let (x, y) = match (want_play, pause_btn, play_btn) {
            (false, Some(b), _) => center(b),
            (true, _, Some(b)) => center(b),
            _ => center(vr), // клик по самому видео переключает паузу почти во всех плеерах
        };
        mouse_click_at_ex(x, y, 1, 90);
        println!("[JARVIS MEDIA] {} in current tab.", if want_play { "PLAY" } else { "PAUSE" });
    } else {
        println!("[JARVIS MEDIA] Current tab video already {}.", if playing { "playing" } else { "paused" });
    }
    true
}

// Быстрый путь (~0.1 с): браузер сообщает Windows название медиа = заголовок вкладки.
// Если оно совпадает с заголовком ОТКРЫТОЙ вкладки - управляем им напрямую, без кликов.
fn smtc_control_current_tab(want_play: bool) -> bool {
    use windows::Media::Control::{
        GlobalSystemMediaTransportControlsSessionManager as Manager,
        GlobalSystemMediaTransportControlsSessionPlaybackStatus as Status,
    };
    let Some(target) = find_active_target_window() else { return false };
    let win_title = unsafe {
        let len = GetWindowTextLengthW(target);
        let mut buf = vec![0u16; (len + 1) as usize];
        GetWindowTextW(target, &mut buf);
        String::from_utf16_lossy(&buf).trim_matches('\0').to_lowercase()
    };
    if win_title.is_empty() {
        return false;
    }
    let run = || -> windows::core::Result<bool> {
        let manager = Manager::RequestAsync()?.get()?;
        let sessions = manager.GetSessions()?;
        for i in 0..sessions.Size()? {
            let session = sessions.GetAt(i)?;
            let title = session
                .TryGetMediaPropertiesAsync()
                .and_then(|op| op.get())
                .and_then(|p| p.Title())
                .map(|t| t.to_string().trim().to_lowercase())
                .unwrap_or_default();
            if title.chars().count() < 3 || !win_title.contains(&title) {
                continue;
            }
            let status = session.GetPlaybackInfo()?.PlaybackStatus()?;
            println!("[JARVIS MEDIA] Current tab matched media session '{}' ({:?})", title, status.0);
            if want_play && status != Status::Playing {
                let _ = session.TryPlayAsync()?.get();
            } else if !want_play && status == Status::Playing {
                let _ = session.TryPauseAsync()?.get();
            }
            return Ok(true);
        }
        Ok(false)
    };
    run().unwrap_or(false)
}

// Держит дерево доступности браузера "прогретым", чтобы поиск видео
// во вкладке занимал доли секунды, а не секунды при первой команде.
fn start_uia_prewarm() {
    std::thread::spawn(|| {
        use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED};
        use windows::Win32::UI::Accessibility::*;
        use windows::Win32::UI::WindowsAndMessaging::GetClassNameW;
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            let Ok(uia) = CoCreateInstance::<_, IUIAutomation>(&CUIAutomation, None, CLSCTX_INPROC_SERVER) else { return };
            let mut last: Option<HWND> = None;
            loop {
                let fg = GetForegroundWindow();
                if !fg.is_invalid() {
                    let mut cls = [0u16; 64];
                    let n = GetClassNameW(fg, &mut cls);
                    let class = String::from_utf16_lossy(&cls[..n.max(0) as usize]);
                    let is_browser = class.starts_with("Chrome_WidgetWin") || class == "MozillaWindowClass";
                    let jarvis = FindWindowW(None, w!("JARVIS ASSISTANT // N.E.X.U.S RUST EDITION")).unwrap_or_default();
                    if is_browser && fg != jarvis {
                        if let Ok(root) = uia.ElementFromHandle(fg) {
                            if let Ok(cond) = uia.CreatePropertyCondition(
                                UIA_ControlTypePropertyId,
                                &windows::core::VARIANT::from(UIA_DocumentControlTypeId.0),
                            ) {
                                let _ = root.FindFirst(TreeScope_Descendants, &cond);
                            }
                        }
                        last = Some(fg);
                    }
                }
                let wait = if last.is_some() { 15000 } else { 5000 };
                std::thread::sleep(std::time::Duration::from_millis(wait));
            }
        }
    });
}

fn media_pause_or_play(want_play: bool) {
    let what = if want_play { "PLAY" } else { "PAUSE" };
    // 1) МГНОВЕННО (~5 мс): если открыта вкладка, совпадающая с медиа-сессией Windows
    if smtc_control_current_tab(want_play) {
        return;
    }
    // 2) МГНОВЕННО (~5-10 мс): системный медиа-центр Windows (YouTube, VK, Twitch, Яндекс, Музыка, плееры).
    // Ставит на паузу любое играющее медиа или снимает с паузы за доли миллисекунды без сканирования экрана!
    if let Ok(true) = media_sessions_control(want_play) {
        println!("[JARVIS MEDIA] Instant {} via Windows SMTC media session.", what);
        return;
    }
    // 3) Запасной вариант для нестандартных плееров без SMTC: поиск кнопки плеера во вкладке
    if current_tab_pause_play(want_play) {
        return;
    }
    // 4) Аппаратная медиа-клавиша Play/Pause
    println!("[JARVIS MEDIA] {} - sending Play/Pause media key.", what);
    press_single_key(VK_MEDIA_PLAY_PAUSE.0 as u8, 1);
}

// Надёжно выводит окно на передний план (Windows блокирует SetForegroundWindow
// для фоновых процессов - короткое нажатие Alt снимает эту блокировку).
fn force_foreground(hwnd: HWND) {
    unsafe {
        if IsIconic(hwnd).as_bool() {
            let _ = ShowWindow(hwnd, SW_RESTORE);
        }
        if GetForegroundWindow() != hwnd {
            keybd_event(VK_MENU.0 as u8, 0, Default::default(), 0);
            keybd_event(VK_MENU.0 as u8, 0, KEYEVENTF_KEYUP, 0);
            let _ = BringWindowToTop(hwnd);
            let _ = SetForegroundWindow(hwnd);
        }
    }
    std::thread::sleep(std::time::Duration::from_millis(25));
}

// Окно сейчас занимает весь монитор (видео/браузер в полноэкранном режиме)?
fn is_window_fullscreen(hwnd: HWND) -> bool {
    use windows::Win32::Foundation::RECT;
    use windows::Win32::Graphics::Gdi::{GetMonitorInfoW, MonitorFromWindow, MONITORINFO, MONITOR_DEFAULTTONEAREST};
    use windows::Win32::UI::WindowsAndMessaging::GetWindowRect;
    unsafe {
        let mut wr = RECT::default();
        if GetWindowRect(hwnd, &mut wr).is_err() {
            return false;
        }
        let mon = MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST);
        let mut mi = MONITORINFO {
            cbSize: std::mem::size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        if !GetMonitorInfoW(mon, &mut mi).as_bool() {
            return false;
        }
        let m = mi.rcMonitor;
        wr.left <= m.left && wr.top <= m.top && wr.right >= m.right && wr.bottom >= m.bottom
    }
}

fn wait_fullscreen_state(hwnd: HWND, want: bool, total_ms: u64) -> bool {
    let mut waited = 0;
    while waited < total_ms {
        if is_window_fullscreen(hwnd) == want {
            return true;
        }
        std::thread::sleep(std::time::Duration::from_millis(60));
        waited += 60;
    }
    is_window_fullscreen(hwnd) == want
}

// Что нашли на странице через UI Automation (дерево доступности браузера)
enum PlayerTarget {
    FullscreenButton(i32, i32), // центр кнопки "на весь экран" плеера
    Video(i32, i32),            // центр самого видео (<video>)
}

fn uia_text_is_fullscreen(t: &str) -> bool {
    let t = t.to_lowercase();
    let enter = t.contains("полноэкран")
        || t.contains("повноекран")
        || t.contains("весь экран")
        || t.contains("весь екран")
        || t.contains("полный экран")
        || t.contains("fullscreen")
        || t.contains("full screen")
        || t.contains("развернуть");
    let exit = t.contains("выйти")
        || t.contains("выход")
        || t.contains("вийти")
        || t.contains("exit")
        || t.contains("свернуть");
    enter && !exit
}

// Ищет на открытой странице плеер: сначала кнопку полноэкранного режима,
// потом сам элемент видео. Работает на любом сайте, в т.ч. когда плеер
// стоит не по центру или находится во фрейме.
fn uia_find_player_target(hwnd: HWND) -> Option<PlayerTarget> {
    use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED};
    use windows::Win32::UI::Accessibility::*;
    use windows::Win32::Foundation::RECT;
    use windows::Win32::UI::WindowsAndMessaging::GetWindowRect;

    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let uia: IUIAutomation = CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER).ok()?;
        let root = uia.ElementFromHandle(hwnd).ok()?;

        let mut wr = RECT::default();
        let _ = GetWindowRect(hwnd, &mut wr);
        let visible = |r: &RECT| -> bool {
            let w = r.right - r.left;
            let h = r.bottom - r.top;
            let cx = r.left + w / 2;
            let cy = r.top + h / 2;
            w > 8 && h > 8 && cx > wr.left && cx < wr.right && cy > wr.top && cy < wr.bottom
        };

        // Браузер (Chrome/Edge/Яндекс/Opera) строит дерево доступности по первому запросу,
        // поэтому делаем несколько попыток.
        for attempt in 0..4 {
            if attempt > 0 {
                std::thread::sleep(std::time::Duration::from_millis(250));
            }
            // Все нужные свойства забираем одним запросом (кэш), иначе на больших
            // страницах поиск занимал бы секунды.
            let Ok(cache) = uia.CreateCacheRequest() else { continue };
            for prop in [
                UIA_BoundingRectanglePropertyId,
                UIA_ControlTypePropertyId,
                UIA_NamePropertyId,
                UIA_HelpTextPropertyId,
                UIA_LocalizedControlTypePropertyId,
                UIA_AriaRolePropertyId,
            ] {
                let _ = cache.AddProperty(prop);
            }
            let all = match uia.CreateTrueCondition().and_then(|c| root.FindAllBuildCache(TreeScope_Descendants, &c, &cache)) {
                Ok(a) => a,
                Err(_) => continue,
            };
            let len = all.Length().unwrap_or(0);
            if len < 5 {
                continue;
            }

            let mut best_video: Option<(i64, RECT)> = None;
            for i in 0..len {
                let Ok(el) = all.GetElement(i) else { continue };
                let Ok(r) = el.CachedBoundingRectangle() else { continue };
                if !visible(&r) {
                    continue;
                }
                let ct = el.CachedControlType().map(|c| c.0).unwrap_or(0);

                // 1) Кнопка "на весь экран"
                if ct == UIA_ButtonControlTypeId.0 || ct == UIA_CheckBoxControlTypeId.0 || ct == UIA_ImageControlTypeId.0 {
                    let name = el.CachedName().map(|b| b.to_string()).unwrap_or_default();
                    let help = el.CachedHelpText().map(|b| b.to_string()).unwrap_or_default();
                    if uia_text_is_fullscreen(&name) || uia_text_is_fullscreen(&help) {
                        println!("[JARVIS VIDEO] UIA: found fullscreen button '{}'", name);
                        return Some(PlayerTarget::FullscreenButton(
                            r.left + (r.right - r.left) / 2,
                            r.top + (r.bottom - r.top) / 2,
                        ));
                    }
                }

                // 2) Элемент видео (самый большой видимый)
                let lct = el.CachedLocalizedControlType().map(|b| b.to_string().to_lowercase()).unwrap_or_default();
                let aria = el.CachedAriaRole().map(|b| b.to_string().to_lowercase()).unwrap_or_default();
                if lct == "video" || lct == "видео" || lct == "відео" || aria == "video" {
                    let area = ((r.right - r.left) as i64) * ((r.bottom - r.top) as i64);
                    if best_video.map(|(a, _)| area > a).unwrap_or(true) {
                        best_video = Some((area, r));
                    }
                }
            }
            if let Some((_, r)) = best_video {
                println!("[JARVIS VIDEO] UIA: found video element {:?}", (r.left, r.top, r.right, r.bottom));
                return Some(PlayerTarget::Video(
                    r.left + (r.right - r.left) / 2,
                    r.top + (r.bottom - r.top) / 2,
                ));
            }
        }
        None
    }
}

fn mouse_click_at(x: i32, y: i32, clicks: usize) {
    mouse_click_at_ex(x, y, clicks, 250);
}

fn mouse_click_at_ex(x: i32, y: i32, clicks: usize, hover_ms: u64) {
    use windows::Win32::Foundation::POINT;
    use windows::Win32::UI::WindowsAndMessaging::{GetCursorPos, SetCursorPos};
    unsafe {
        let mut old = POINT::default();
        let had_old = GetCursorPos(&mut old).is_ok();
        let _ = SetCursorPos(x, y);
        // небольшое движение, чтобы плеер показал свои кнопки
        std::thread::sleep(std::time::Duration::from_millis(30));
        let _ = SetCursorPos(x + 1, y);
        std::thread::sleep(std::time::Duration::from_millis(30));
        let _ = SetCursorPos(x, y);
        std::thread::sleep(std::time::Duration::from_millis(hover_ms));
        for _ in 0..clicks {
            mouse_event(MOUSEEVENTF_LEFTDOWN, 0, 0, 0, 0);
            std::thread::sleep(std::time::Duration::from_millis(15));
            mouse_event(MOUSEEVENTF_LEFTUP, 0, 0, 0, 0);
            std::thread::sleep(std::time::Duration::from_millis(45));
        }
        std::thread::sleep(std::time::Duration::from_millis(80));
        if had_old {
            let _ = SetCursorPos(old.x, old.y);
        }
    }
}

fn video_fullscreen_on() {
    let Some(target) = find_active_target_window() else {
        println!("[JARVIS VIDEO] No window with video found for fullscreen.");
        return;
    };
    force_foreground(target);
    if is_window_fullscreen(target) {
        println!("[JARVIS VIDEO] Window is already fullscreen.");
        return;
    }

    let title = unsafe {
        let len = GetWindowTextLengthW(target);
        let mut buf = vec![0u16; (len + 1) as usize];
        GetWindowTextW(target, &mut buf);
        String::from_utf16_lossy(&buf).to_lowercase()
    };

    // 1) YouTube / Twitch / видеоплееры - клавиша F (самый быстрый и надёжный способ)
    let f_key_sites = title.contains("youtube") || title.contains("twitch") || title.contains("netflix")
        || title.contains("vlc") || title.contains("potplayer");
    if f_key_sites {
        press_single_key(b'F', 1);
        if wait_fullscreen_state(target, true, 800) {
            println!("[JARVIS VIDEO] Fullscreen ON via F key.");
            return;
        }
    }

    // 2) Любой сайт: находим плеер на странице
    match uia_find_player_target(target) {
        Some(PlayerTarget::FullscreenButton(x, y)) => {
            mouse_click_at(x, y, 1);
            if wait_fullscreen_state(target, true, 1000) {
                println!("[JARVIS VIDEO] Fullscreen ON via player's fullscreen button.");
                return;
            }
            // кнопка не сработала - пробуем видео
            if let Some(PlayerTarget::Video(vx, vy)) = uia_find_player_target(target) {
                mouse_click_at(vx, vy, 2);
                if wait_fullscreen_state(target, true, 1000) {
                    println!("[JARVIS VIDEO] Fullscreen ON via double-click on video.");
                    return;
                }
            }
        }
        Some(PlayerTarget::Video(x, y)) => {
            mouse_click_at(x, y, 2);
            if wait_fullscreen_state(target, true, 1000) {
                println!("[JARVIS VIDEO] Fullscreen ON via double-click on video.");
                return;
            }
        }
        None => println!("[JARVIS VIDEO] UIA: player not found on page."),
    }

    // 3) Клавиша F для остальных сайтов (если ещё не пробовали)
    if !f_key_sites {
        force_foreground(target);
        press_single_key(b'F', 1);
        if wait_fullscreen_state(target, true, 800) {
            println!("[JARVIS VIDEO] Fullscreen ON via F key.");
            return;
        }
    }

    // 4) Последний вариант - полноэкранный режим самого браузера (F11)
    force_foreground(target);
    press_single_key(VK_F11.0 as u8, 1);
    if wait_fullscreen_state(target, true, 900) {
        println!("[JARVIS VIDEO] Fullscreen ON via browser F11.");
    } else {
        println!("[JARVIS VIDEO] Could not switch the window to fullscreen.");
    }
}

fn run_single_command_action(key: &str) {
    println!("[JARVIS CORE] Fast executing action: {}", key);

    match key {
        "media_pause" => media_pause_or_play(false),
        "media_play" => media_pause_or_play(true),
        "fullscreen_on" => video_fullscreen_on(),
        "desktop" => minimize_all_windows_except_jarvis(),
        "explorer" => shell_open("explorer.exe"),
        "taskmgr" => {
            if Command::new("taskmgr.exe")
                .env("__COMPAT_LAYER", "RunAsInvoker")
                .spawn()
                .is_err()
            {
                shell_open("taskmgr.exe");
            }
        }
        "calc" => shell_open("calc.exe"),
        "notepad" => shell_open("notepad.exe"),
        "google" | "browser" => open_google_chrome("https://www.google.com"),
        "youtube" => open_google_chrome("https://www.youtube.com"),
        "yandex" => open_google_chrome("https://ya.ru"),
        "telegram" => {
            let tg_path = {
                if let Ok(lock) = TELEGRAM_PATH.lock() {
                    lock.clone().unwrap_or_else(load_telegram_path_from_disk)
                } else {
                    load_telegram_path_from_disk()
                }
            };
            println!("[JARVIS TELEGRAM] Opening Telegram via persistent path: '{}'", tg_path);
            if Path::new(&tg_path).exists() {
                shell_open(&tg_path);
            } else {
                let fallback_desk = get_default_desktop_telegram_path();
                if Path::new(&fallback_desk).exists() {
                    shell_open(&fallback_desk);
                } else {
                    shell_open("tg:");
                }
            }
        }
        "music" => shell_open("https://music.youtube.com"),
        "app_program" => shell_open("shell:AppsFolder"),
        "recycle" => unsafe {
            let _ = SHEmptyRecycleBinW(None, PCWSTR::null(), 7);
        },
        "close_win" => {
            close_active_window();
        }
        "close_all_wins" => {
            close_all_windows_except_jarvis();
        }
        "close_tab" => {
            if let Some(target) = find_active_target_window() {
                unsafe {
                    let _ = SetForegroundWindow(target);
                }
                std::thread::sleep(std::time::Duration::from_millis(12));
            }
            press_key_combo(VK_CONTROL.0 as u8, b'W');
        }
        "close_all_tabs" => {
            press_key_combo(VK_CONTROL.0 as u8, VK_F4.0 as u8);
        }
        "vol_up" => {
            press_single_key(VK_VOLUME_UP.0 as u8, 4);
        }
        "vol_down" => {
            press_single_key(VK_VOLUME_DOWN.0 as u8, 4);
        }
        // Один шаг медиа-клавиши громкости в Windows = 2%
        // Мгновенно через Core Audio; если недоступно - медиа-клавишами (шаг 2%)
        "vol_up_50" => {
            if !change_system_volume(0.50) { press_single_key(VK_VOLUME_UP.0 as u8, 25); }
        }
        "vol_down_50" => {
            if !change_system_volume(-0.50) { press_single_key(VK_VOLUME_DOWN.0 as u8, 25); }
        }
        "vol_up_70" => {
            if !change_system_volume(0.70) { press_single_key(VK_VOLUME_UP.0 as u8, 35); }
        }
        "vol_down_70" => {
            if !change_system_volume(-0.70) { press_single_key(VK_VOLUME_DOWN.0 as u8, 35); }
        }
        "yt_last" => open_last_youtube_video(),
        "vol_mute" => {
            std::thread::sleep(std::time::Duration::from_millis(650));
            press_single_key(VK_VOLUME_MUTE.0 as u8, 1);
        }
        "vol_unmute" => {
            press_single_key(VK_VOLUME_MUTE.0 as u8, 1);
            std::thread::sleep(std::time::Duration::from_millis(25));
            let _ = play_jarvis_audio("vol_unmute");
        }
        "screen" => {
            capture_and_save_screenshot();
        }
        "time" => {
            send_ui_js("if (window.showVoiceTime) window.showVoiceTime();".to_string());
        }
        "lock" => {
            std::thread::sleep(std::time::Duration::from_millis(550));
            let _ = Command::new("rundll32.exe")
                .creation_flags(CREATE_NO_WINDOW)
                .args(["user32.dll,LockWorkStation"])
                .spawn();
        }
        "sleep" => {
            std::thread::sleep(std::time::Duration::from_millis(900));
            let _ = Command::new("rundll32.exe")
                .creation_flags(CREATE_NO_WINDOW)
                .args(["powrprof.dll,SetSuspendState", "0,1,0"])
                .spawn();
        }
        "reboot" => {
            let _ = Command::new("shutdown")
                .creation_flags(CREATE_NO_WINDOW)
                .args(["/r", "/t", "10", "/c", "Перезагрузка по команде Джарвиса"])
                .spawn();
        }
        "shutdown" => {
            let _ = Command::new("shutdown")
                .creation_flags(CREATE_NO_WINDOW)
                .args(["/s", "/t", "15", "/c", "Выключение по команде Джарвиса"])
                .spawn();
        }
        "mic_off" => {
            MIC_LISTENING.store(false, Ordering::Relaxed);
            send_ui_js("if (window.setMicListeningState) window.setMicListeningState(false, false);".to_string());
            println!("[JARVIS CORE] Microphone muted.");
        }
        "mic_on" => {
            MIC_LISTENING.store(true, Ordering::Relaxed);
            send_ui_js("if (window.setMicListeningState) window.setMicListeningState(true, false);".to_string());
            println!("[JARVIS CORE] Microphone activated.");
        }
        "sysinfo" => {
            send_ui_js("if (window.showSysPanel) window.showSysPanel();".to_string());
            push_system_info_to_ui();
        }
        "sysinfo_hide" => {
            send_ui_js("if (window.hideSysPanel) window.hideSysPanel();".to_string());
            stop_sysmon();
        }
        _ => {
            println!("[JARVIS CORE] Unhandled command: {}", key);
        }
    }
}

fn execute_jarvis_commands_sequence(keys: Vec<String>) {
    if keys.is_empty() {
        return;
    }
    let signature = keys.join("+");
    let debounce_ms: u128 = if signature == "mic_on" || signature == "mic_off" { 450 } else { 1400 };
    if let Ok(mut lock) = LAST_CMD_EXEC.lock() {
        if let Some((ref prev_sig, prev_time)) = *lock {
            let elapsed = prev_time.elapsed().as_millis();
            if elapsed < debounce_ms {
                let prev_parts: Vec<&str> = prev_sig.split('+').collect();
                let is_subset = keys.iter().all(|k| prev_parts.contains(&k.as_str()));
                if prev_sig == &signature || is_subset {
                    println!("[JARVIS CORE] Skipping duplicate/subset command sequence within {}ms: {}", debounce_ms, signature);
                    return;
                }
            }
        }
        *lock = Some((signature.clone(), std::time::Instant::now()));
    }

    std::thread::spawn(move || {
        println!("[JARVIS CORE] Fast executing command sequence ({} commands): {:?}", keys.len(), keys);
        // Если команда одна — проигрываем её именную озвучку, если пакет из 2-5 команд —
        // проигрываем короткое подтверждение и молниеносно выполняем все действия без ожидания конца аудио!
        if keys.len() == 1 {
            let k = &keys[0];
            if k != "vol_unmute" {
                let _ = play_jarvis_audio(k);
            }
            run_single_command_action(k);
        } else {
            let first = &keys[0];
            if first != "vol_unmute" {
                let _ = play_jarvis_audio("ack");
            }
            for (idx, k) in keys.iter().enumerate() {
                if idx > 0 {
                    // Короткий интервал 90 мс между действиями, чтобы Windows успевала обработать фокус окон
                    std::thread::sleep(std::time::Duration::from_millis(90));
                }
                run_single_command_action(k);
            }
        }
    });
}

fn execute_jarvis_command(key: &str) {
    execute_jarvis_commands_sequence(vec![key.to_string()]);
}

fn is_self_echo(q: &str) -> bool {
    // Reject Jarvis's own 1st-person spoken responses if picked up by speaker bleed / loopback
    let echo_phrases = [
        "выполняю сэр",
        "выполнил команду",
        "включил анализ",
        "вывел в отдельное",
        "бросаю на рабочий стол",
        "сворачиваю все окна",
        "ставлю на паузу",
        "снимаю с паузы",
        "продолжаю воспроизведение",
        "закрываю все окна",
        "закрываю текущее окно",
        "закрываю вкладку",
        "открываю телеграм",
        "октрываю телеграм",
        "открываю гугл",
        "открываю ютуб",
        "открываю видео",
        "открываю калькулятор",
        "открываю канкулятор",
        "открываю диспетчер",
        "открываю диспечер",
        "очищаю корзину",
        "делаю скриншот",
        "включаю музыку",
        "прибавил громкость",
        "убавил громкость",
        "увеличил звук на",
        "уменьшил звук на",
        "выключаю звук",
        "включаю звук",
        "блокирую экран",
        "включаю микрофон",
        "выключаю микрофон",
        "отправляю компьютер",
        "отпровляю компютер",
        "перезапускаю компьютер",
        "перезапускаю компютер",
        "выключаю компьютер",
        "выключаю компютер",
        "до новых встреч",
        "здравствуйте сэр",
        "все системы в норме",
    ];
    echo_phrases.iter().any(|p| q.contains(p))
}

fn normalize_voice_text(query: &str) -> String {
    let cleaned: String = query
        .to_lowercase()
        .replace('ё', "е")
        .chars()
        .map(|c| if c.is_alphanumeric() || c.is_whitespace() { c } else { ' ' })
        .collect();
    let collapsed = cleaned.split_whitespace().collect::<Vec<_>>().join(" ");
    collapsed
        .replace("робоч", "рабоч")
        .replace("робот", "рабоч")
        .replace("рабыч", "рабоч")
        .replace("робич", "рабоч")
        .replace("работч", "рабоч")
        .replace("десктоп", "desktop")
        .replace("столик", "стол")
        .replace("yutub", "ютуб")
        .replace("youtube", "ютуб")
        .replace("ютюб", "ютуб")
        .replace("ютуп", "ютуб")
        .replace("ютубчик", "ютуб")
        .replace("gugl", "гугл")
        .replace("google", "гугл")
        .replace("гугол", "гугл")
        .replace("гугле", "гугл")
        .replace("хром", "гугл")
        .replace("chrome", "гугл")
        .replace("откріть", "открыть")
        .replace("открить", "открыть")
        .replace("открой", "открыть")
        .replace("відкрий", "открыть")
        .replace("kalkulyator", "калькулятор")
        .replace("calculator", "калькулятор")
        .replace("канкулятор", "калькулятор")
        .replace("калкулятор", "калькулятор")
        .replace("кулькулятор", "калькулятор")
        .replace("кальк", "калькулятор")
        .replace("provodnik", "проводник")
        .replace("диспетчер задач", "диспетчер")
        .replace("диспечер", "диспетчер")
        .replace("деспетчер", "диспетчер")
        .replace("скреншот", "скриншот")
        .replace("скріншот", "скриншот")
        .replace("скрін", "скрин")
        .replace("telegram", "телеграм")
        .replace("тилиграм", "телеграм")
        .replace("тіліграм", "телеграм")
        .replace("телеграмм", "телеграм")
        .replace("телеграму", "телеграм")
        .replace("телеграмма", "телеграм")
        .replace("микрафон", "микрофон")
        .replace("мікрофон", "микрофон")
}

// "на 50%", "на пятьдесят процентов", "полтинник" -> 50; "на 70", "семьдесят" -> 70
fn volume_amount(q: &str) -> u32 {
    let padded = format!(" {} ", q);
    if padded.contains(" 70") || q.contains("семьдесят") || q.contains("семидесят") {
        70
    } else if padded.contains(" 50") || q.contains("пятьдесят") || q.contains("пятидесят") || q.contains("полтинник") || q.contains("половин") {
        50
    } else {
        0
    }
}

// Направление громкости: Some(true) = громче, Some(false) = тише.
// Устойчиво к ошибкам распознавания ("громкасть", "грамкость", "сбавь", "минус 50" и т.п.).
fn volume_direction(q: &str) -> Option<bool> {
    let padded = format!(" {} ", q);
    let has_vol_word = q.contains("громк")
        || q.contains("громкас")
        || q.contains("грамк")
        || q.contains("звук")
        || q.contains("звуч")
        || q.contains("volume");
    // Сильные слова - работают даже без слова "громкость"
    let strong_down = ["уменьш", "умень", "умеш", "убав", "тише", "потиш", "приглуш", "пониз", "пониж"];
    let strong_up = ["увелич", "прибав", "громче", "погромч", "повыс", "повыш"];
    // Слабые слова - только вместе со словом "громкость"/"звук"
    let weak_down = ["сбав", "сниз", "сниж", "опуст", "минус", "меньше", "ниже", "скинь", "скинуть", "убери на", "тихо"];
    let weak_up = ["добав", "подним", "подыми", "подними", "плюс", "больше", "выше", "накин", "повыси"];
    if strong_down.iter().any(|w| q.contains(w)) {
        return Some(false);
    }
    if strong_up.iter().any(|w| q.contains(w)) || padded.contains(" громко ") {
        return Some(true);
    }
    if has_vol_word {
        if weak_down.iter().any(|w| q.contains(w)) {
            return Some(false);
        }
        if weak_up.iter().any(|w| q.contains(w)) {
            return Some(true);
        }
    }
    None
}

fn match_voice_command(q: &str, listening: bool) -> Option<&'static str> {
    let padded = format!(" {} ", q);

    let has_mic = q.contains("микрофон") || padded.contains(" микро ");
    let is_activation = (has_mic
        && (q.contains("включ")
            || q.contains("вруб")
            || q.contains("актив")
            || q.contains("работ")
            || q.contains("верн")
            || q.contains("старт")))
        || q.contains("начни слушать")
        || q.contains("слушай команды")
        || q.contains("слушай меня");
    let is_deactivation = (has_mic
        && (q.contains("выключ")
            || q.contains("отключ")
            || q.contains("выруб")
            || q.contains("заглуш")
            || q.contains("убер")
            || q.contains("стоп")
            || q.contains("останов")))
        || q.contains("не слушай")
        || q.contains("перестань слушать")
        || q.contains("помолчи")
        || q.contains("режим тишины");

    if !listening {
        if is_activation {
            return Some("mic_on");
        }
        return None;
    }

    if is_deactivation {
        return Some("mic_off");
    }
    if is_activation {
        return Some("mic_on");
    }

    // ===== ВИДЕО: полноэкранный режим, пауза, продолжить =====
    // Проверяется ДО остальных команд, т.к. фразы содержат "видео", "экран",
    // которые иначе открыли бы ютуб / скриншот.
    let has_fullscreen = q.contains("полноэкран")
        || q.contains("полно экран")
        || q.contains("полный экран")
        || q.contains("весь экран")
        || q.contains("большой экран")
        || q.contains("широкий экран")
        || q.contains("во весь")
        || q.contains("на весь")
        || q.contains("фулскрин")
        || q.contains("фул скрин")
        || q.contains("фуллскрин")
        || q.contains("фулл скрин")
        || q.contains("fullscreen")
        || q.contains("full screen");
    if has_fullscreen || q.contains("разверни видео") || q.contains("разверни ролик") {
        return Some("fullscreen_on");
    }

    let is_resume = q.contains("продолж")
        || q.contains("возобнов")
        || q.contains("сними с паузы")
        || q.contains("сними паузу")
        || q.contains("убери паузу")
        || q.contains("сними с пауз")
        || q.contains("сними пауз")
        || q.contains("сняти с пауз")
        || q.contains("сними с пауз")
        || q.contains("сними с паузу")
        || q.contains("сними с пауза")
        || q.contains("отпаузь")
        || q.contains("сними стоп")
        || padded.contains(" плей ")
        || padded.contains(" play ")
        || q.contains("воспроизвед")
        || q.contains("дальше смотр")
        || q.contains("смотрим дальше")
        || q.contains("запусти видео")
        || q.contains("включи видео обратно");
    if is_resume {
        return Some("media_play");
    }
    let is_pause = q.contains("пауз")
        || q.contains("приостанов")
        || q.contains("останови видео")
        || q.contains("остановь видео")
        || q.contains("стоп видео")
        || q.contains("видео стоп")
        || q.contains("останови ролик")
        || q.contains("стоп ролик")
        || q.contains("останови музык")
        || q.contains("стоп музык")
        || padded.contains(" pause ");
    if is_pause {
        return Some("media_pause");
    }

    // ===== «Открой видео»: последнее видео с YouTube с того же места =====
    let has_vid = q.contains("видео") || q.contains("видос") || q.contains("ролик");
    if has_vid
        && (q.contains("открыть") || q.contains("последн") || q.contains("верни") || q.contains("прошл") || q.contains("недосмотр"))
    {
        return Some("yt_last");
    }

    let is_sys_word = q.contains("анализ")
        || q.contains("диагностик")
        || q.contains("статус систем")
        || q.contains("состояние систем")
        || q.contains("проверь систем")
        || q.contains("проверка систем")
        || q.contains("мониторинг систем")
        || q.contains("температур")
        || q.contains("оперативк")
        || q.contains("оперативн")
        || padded.contains(" озу ")
        || padded.contains(" ram ")
        || q.contains("нагрузка систем")
        || q.contains("характеристик");
    let is_hide_word = q.contains("закрой")
        || q.contains("закрыть")
        || q.contains("скрой")
        || q.contains("скрыть")
        || q.contains("убери")
        || q.contains("убрать")
        || q.contains("спрячь")
        || q.contains("выключи");

    if is_sys_word && is_hide_word {
        Some("sysinfo_hide")
    } else if is_sys_word {
        Some("sysinfo")
    } else if q.contains("вкладк") && q.contains("все") {
        Some("close_all_tabs")
    } else if q.contains("закрой вкладк")
        || q.contains("закрыть вкладк")
        || q.contains("убери вкладк")
        || q.contains("минус вкладк")
        || (q.contains("вкладк") && (q.contains("закр") || q.contains("убер") || q.contains("выкл")))
    {
        Some("close_tab")
    } else if q.contains("закрой все")
        || q.contains("закрыть все")
        || q.contains("закрой окна")
        || q.contains("закрыть окна")
        || q.contains("убери все окна")
        || q.contains("закрой приложения")
        || q.contains("закрыть приложения")
        || q.contains("закрой предложения")
        || q.contains("закрыть предложения")
        || q.contains("закрой программы")
        || q.contains("закрыть программы")
        || q.contains("выключи все окна")
        || q.contains("выключи все программы")
    {
        Some("close_all_wins")
    } else if q.contains("закрой окно")
        || q.contains("закрыть окно")
        || q.contains("закрой это окно")
        || q.contains("закрой текущ")
        || q.contains("закрой активн")
        || q.contains("убери окно")
        || q.contains("выключи окно")
        || q.contains("выруби окно")
        || q.contains("закрой приложение")
        || q.contains("закрыть приложение")
        || q.contains("закрой программу")
        || q.contains("закрыть программу")
        || q.trim() == "закрой"
        || q.trim() == "закрыть"
    {
        Some("close_win")
    } else if q.contains("телеграм") || q.contains("телегу") || q.contains("телега") || padded.contains(" тг ") {
        Some("telegram")
    } else if q.contains("калькулятор") || q.contains("считалк") || padded.contains(" calc ") {
        Some("calc")
    } else if q.contains("ютуб") || q.contains("открыть видео") || q.contains("включи видео") || q.contains("открыть видос") || q.contains("открыть ролик") {
        Some("youtube")
    } else if q.contains("включи музык") || q.contains("открыть музык") || q.contains("запусти музык") || q.contains("яндекс музык") || q.contains("ютуб музык") || q.trim() == "музыка" || q.trim() == "музыку" || q.contains("плейлист") {
        Some("music")
    } else if q.contains("гугл") || q.contains("открыть браузер") || q.contains("запусти браузер") || q.trim() == "браузер" {
        Some("google")
    } else if q.contains("яндекс") || q.contains("yandex") {
        Some("yandex")
    } else if q.contains("блокнот") || q.contains("notepad") || q.contains("открыть заметк") {
        Some("notepad")
    } else if q.contains("проводник")
        || q.contains("мой компьютер")
        || q.contains("этот компьютер")
        || q.contains("открыть папк")
        || q.contains("explorer")
    {
        Some("explorer")
    } else if q.contains("диспетчер") || q.contains("taskmgr") || q.contains("диспетчер задач") {
        Some("taskmgr")
    } else if q.contains("очисти корзин") || q.contains("очистить корзин") || q.contains("очистка корзин") || q.trim() == "корзина" || q.trim() == "корзину" {
        Some("recycle")
    } else if (q.contains("звук") && (q.contains("выключ") || q.contains("отключ") || q.contains("выруб") || q.contains("убер") || q.contains("заглуш") || q.contains("без") || q.contains("ноль")))
        || padded.contains(" mute ")
        || q.contains("мьют")
        || q.contains("заткнись")
        || q.contains("глуши")
    {
        Some("vol_mute")
    } else if (q.contains("звук") && (q.contains("включ") || q.contains("верн") || q.contains("вруб") || q.contains("восстанов") || q.contains("дай")))
        || padded.contains(" unmute ")
        || q.contains("размьют")
    {
        Some("vol_unmute")
    } else if let Some(up) = volume_direction(q) {
        let amount = volume_amount(q);
        Some(match (up, amount) {
            (true, 70) => "vol_up_70",
            (true, 50) => "vol_up_50",
            (true, _) => "vol_up",
            (false, 70) => "vol_down_70",
            (false, 50) => "vol_down_50",
            (false, _) => "vol_down",
        })
    } else if q.contains("заблокируй") || q.contains("блокир") || q.contains("блок экран") || q.contains("залочь") {
        Some("lock")
    } else if q.contains("скриншот")
        || q.contains("снимок экрана")
        || q.contains("сделай снимок")
        || q.contains("сделать снимок")
        || q.contains("скрин")
        || q.contains("сфоткай экран")
        || q.contains("сфотографируй экран")
        || q.contains("заскринь")
        || q.contains("фото экрана")
        || q.contains("захват экрана")
        || q.contains("сохрани экран")
        || q.contains("сними экран")
    {
        Some("screen")
    } else if q.contains("закрой вкладк") || q.contains("закрыть вкладк") || q.contains("убери вкладк") {
        Some("close_tab")
    } else if q.contains("сверни все")
        || q.contains("свернуть все")
        || q.contains("сверни окна")
        || q.contains("свернуть окна")
        || q.contains("прячь окна")
        || q.contains("скрой окна")
        || q.contains("рабочий стол")
        || q.contains("на рабочий стол")
        || q.contains("покажи рабочий")
        || q.contains("покажи стол")
        || q.trim() == "сверни"
        || q.trim() == "свернуть"
        || q.contains("desktop")
    {
        Some("desktop")
    } else if q.contains("сколько времени")
        || q.contains("сколько время")
        || q.contains("который час")
        || q.contains("сколько сейчас времени")
        || q.contains("текущее время")
        || q.contains("точное время")
        || q.contains("скажи время")
        || q.contains("покажи время")
        || q.trim() == "время"
    {
        Some("time")
    } else if q.contains("меню программ")
        || q.contains("список программ")
        || q.contains("все программы")
        || q.contains("открыть программы")
        || q.contains("открыть приложения")
        || q.trim() == "программы"
        || q.trim() == "приложения"
    {
        Some("app_program")
    } else if q.contains("спящий") || padded.contains(" сон ") || q.contains("в сон") || q.contains("усни") || q.contains("гибернац") || q.contains("усыпи") {
        Some("sleep")
    } else if q.contains("перезагру") || q.contains("ребут") || q.contains("рестарт") || q.contains("перезапус") {
        Some("reboot")
    } else if ((q.contains("выключ") || q.contains("выруб") || q.contains("отключ") || q.contains("погаси"))
        && (q.contains("комп") || padded.contains(" пк ") || q.contains("систем") || q.contains("ноут")))
        || q.contains("заверши работу")
        || q.contains("завершение работы")
    {
        Some("shutdown")
    } else {
        None
    }
}

// Расстояние Левенштейна по символам (для нечёткого поиска слова "Джарвис")
fn levenshtein(a: &str, b: &str) -> usize {
    let a: Vec<char> = a.chars().collect();
    let b: Vec<char> = b.chars().collect();
    let mut prev: Vec<usize> = (0..=b.len()).collect();
    let mut cur = vec![0; b.len() + 1];
    for i in 1..=a.len() {
        cur[0] = i;
        for j in 1..=b.len() {
            let cost = if a[i - 1] == b[j - 1] { 0 } else { 1 };
            cur[j] = (prev[j] + 1).min(cur[j - 1] + 1).min(prev[j - 1] + cost);
        }
        std::mem::swap(&mut prev, &mut cur);
    }
    prev[b.len()]
}

// Слово-активатор "Джарвис" с типичными ошибками распознавания:
// джервис, жарвиз, джарвиз, чарвис, гарвис, джавис, jarvis, jervis, джарвісе...
fn is_wake_word(w: &str) -> bool {
    const PREFIXES: [&str; 16] = [
        "джарв", "жарв", "джерв", "жерв", "чарв", "джаврис", "джавис", "джарбис", "джорвис", "дарвис",
        "jarv", "jerv", "jarw", "гарвис", "джарвіс", "шарвис",
    ];
    if PREFIXES.iter().any(|p| w.starts_with(p)) {
        return true;
    }
    let len = w.chars().count();
    if !(5..=10).contains(&len) {
        return false;
    }
    let first = w.chars().next().unwrap_or(' ');
    if !"джчгшзjgчy".contains(first) {
        return false;
    }
    // убираем окончания (джарвису, джарвиса, джарвисом)
    let base: String = {
        let mut t = w.to_string();
        for suf in ["ом", "у", "а", "е"] {
            if t.chars().count() > 6 && t.ends_with(suf) {
                t = t[..t.len() - suf.len()].to_string();
                break;
            }
        }
        t
    };
    ["джарвис", "жарвис", "jarvis", "джарвиз"]
        .iter()
        .any(|target| levenshtein(&base, target) <= 2)
}

// Убирает "Джарвис" из фразы. Возвращает (было ли слово, остаток фразы).
// Учитывает и случай, когда имя распозналось двумя словами ("джар вис").
fn strip_wake_word(q: &str) -> (bool, String) {
    let words: Vec<&str> = q.split_whitespace().collect();
    let mut found = false;
    let mut rest: Vec<&str> = Vec::new();
    let mut i = 0;
    while i < words.len() {
        if is_wake_word(words[i]) {
            found = true;
            i += 1;
            continue;
        }
        if i + 1 < words.len() {
            let joined = format!("{}{}", words[i], words[i + 1]);
            if joined.chars().count() >= 6 && is_wake_word(&joined) {
                found = true;
                i += 2;
                continue;
            }
        }
        rest.push(words[i]);
        i += 1;
    }
    (found, rest.join(" "))
}

fn wake_window_active() -> bool {
    if let Ok(lock) = WAKE_UNTIL.lock() {
        if let Some(until) = *lock {
            return std::time::Instant::now() < until;
        }
    }
    false
}

fn set_wake_window(on: bool) {
    if let Ok(mut lock) = WAKE_UNTIL.lock() {
        *lock = if on {
            Some(std::time::Instant::now() + std::time::Duration::from_millis(WAKE_WINDOW_MS))
        } else {
            None
        };
    }
}

fn is_multi_cmd_connector(w: &str) -> bool {
    matches!(
        w,
        "и" | "а" | "потом" | "затем" | "после" | "далее" | "дальше" | "плюс" | "еще" | "также" | "заодно" | "следом"
    )
}

// Проверяет, начинается ли со слова `w` новая команда (глагол-действие или прямое название команды),
// чтобы точно разделять 3-4 команды, сказанные подряд без союза "и".
fn is_command_action_starter(w: &str) -> bool {
    w.starts_with("откр")
        || w.starts_with("запуст")
        || w.starts_with("закр")
        || w.starts_with("сверн")
        || w.starts_with("разверн")
        || w.starts_with("включ")
        || w.starts_with("выключ")
        || w.starts_with("отключ")
        || w.starts_with("сдел")
        || w.starts_with("очист")
        || w.starts_with("прибав")
        || w.starts_with("убав")
        || w.starts_with("увелич")
        || w.starts_with("уменьш")
        || w.starts_with("сбав")
        || w.starts_with("сниз")
        || w.starts_with("добав")
        || w.starts_with("подним")
        || w.starts_with("повыс")
        || w.starts_with("пониз")
        || w.starts_with("покаж")
        || w.starts_with("скро")
        || w.starts_with("скры")
        || w.starts_with("убер")
        || w.starts_with("сним")
        || w.starts_with("постав")
        || w.starts_with("останов")
        || w.starts_with("продолж")
        || w.starts_with("пауз")
        || w.starts_with("заблок")
        || w.starts_with("перезагр")
        || w.starts_with("перезапус")
        || w.starts_with("скольк")
        || w.starts_with("котор")
        || w == "анализ"
        || w == "скриншот"
        || w == "скрин"
        || w == "спящий"
}

// Распознаёт все команды внутри одного логического сегмента (даже если пользователь перечислил несколько
// объектов подряд без повторения глагола, например: "открой телеграм калькулятор блокнот и ютуб").
fn extract_commands_from_segment(seg: &str, listening: bool) -> Vec<&'static str> {
    let seg_words: Vec<&str> = seg.split_whitespace().collect();
    if seg_words.is_empty() {
        return Vec::new();
    }

    let mut found: Vec<&'static str> = Vec::new();
    let mut i = 0;

    while i < seg_words.len() && found.len() < 5 {
        let max_len = (seg_words.len() - i).min(4);
        let mut matched_here: Option<(&'static str, usize)> = None;

        // Сначала проверяем минимальное окно (1..=4 слов), которое образует команду,
        // и расширяем его только если расширение уточняет ту же команду (например "закрой" -> "закрой все окна" или "анализ" -> "скрой анализ"),
        // но НЕ поглощает следующую самостоятельную команду!
        for len in 1..=max_len {
            let sub = seg_words[i..i + len].join(" ");
            if let Some(mut cmd) = match_voice_command(&sub, listening) {
                let mut used_len = len;
                for ext_len in (len + 1)..=max_len {
                    let last_word = seg_words[i + ext_len - 1];
                    // Если новое слово само по себе является другой командой (например "калькулятор" после "открой телеграм"),
                    // не присоединяем его к первой команде!
                    if let Some(word_cmd) = match_voice_command(last_word, listening) {
                        if word_cmd != cmd {
                            break;
                        }
                    }
                    let ext_sub = seg_words[i..i + ext_len].join(" ");
                    if let Some(ext_cmd) = match_voice_command(&ext_sub, listening) {
                        // Разрешаем уточнение команды (например sysinfo -> sysinfo_hide, close_win -> close_all_wins/close_tab)
                        if ext_cmd == cmd
                            || (cmd == "sysinfo" && ext_cmd == "sysinfo_hide")
                            || (cmd == "close_win" && (ext_cmd == "close_all_wins" || ext_cmd == "close_tab" || ext_cmd == "close_all_tabs" || ext_cmd == "sysinfo_hide"))
                            || (cmd == "close_tab" && ext_cmd == "close_all_tabs")
                            || (cmd == "vol_up" && (ext_cmd == "vol_up_50" || ext_cmd == "vol_up_70"))
                            || (cmd == "vol_down" && (ext_cmd == "vol_down_50" || ext_cmd == "vol_down_70"))
                        {
                            cmd = ext_cmd;
                            used_len = ext_len;
                        }
                    }
                }
                matched_here = Some((cmd, used_len));
                break;
            }
        }

        if let Some((cmd, step)) = matched_here {
            if found.last().copied() != Some(cmd) {
                found.push(cmd);
            }
            i += step;
        } else {
            i += 1;
        }
    }

    if found.is_empty() {
        if let Some(cmd) = match_voice_command(seg, listening) {
            found.push(cmd);
        }
    }

    // Если в сегменте прозвучало число (50/70), но оно не попало в окно из 4 слов
    // ("уменьши пожалуйста громкость на 50") - уточняем команду громкости.
    let amount = volume_amount(seg);
    if amount > 0 {
        for c in found.iter_mut() {
            *c = match (*c, amount) {
                ("vol_up", 50) => "vol_up_50",
                ("vol_up", 70) => "vol_up_70",
                ("vol_down", 50) => "vol_down_50",
                ("vol_down", 70) => "vol_down_70",
                (other, _) => other,
            };
        }
    }

    found
}

// Извлекает из произнесённой фразы от 1 до 5 команд строго в том порядке, в котором пользователь их назвал.
fn extract_commands_from_phrase(q: &str, listening: bool) -> Vec<&'static str> {
    if q.trim().is_empty() {
        return Vec::new();
    }
    if !listening {
        return match_voice_command(q, false).into_iter().collect();
    }

    let words: Vec<&str> = q
        .split_whitespace()
        .filter(|w| !is_wake_word(w))
        .collect();

    if words.is_empty() {
        return Vec::new();
    }

    // 1. Разбиваем фразу на отдельные сегменты команд по союзам и глаголам-действиям
    let mut segments: Vec<String> = Vec::new();
    let mut cur: Vec<&str> = Vec::new();

    for &w in &words {
        if is_multi_cmd_connector(w) {
            if !cur.is_empty() {
                segments.push(cur.join(" "));
                cur.clear();
            }
            continue;
        }
        if !cur.is_empty() && is_command_action_starter(w) {
            let cur_str = cur.join(" ");
            if match_voice_command(&cur_str, listening).is_some() {
                segments.push(cur_str);
                cur.clear();
            }
        }
        cur.push(w);
    }
    if !cur.is_empty() {
        segments.push(cur.join(" "));
    }

    let mut results: Vec<&'static str> = Vec::new();
    for seg in &segments {
        if results.len() >= 5 {
            break;
        }
        let seg_cmds = extract_commands_from_segment(seg, listening);
        for cmd in seg_cmds {
            if results.len() >= 5 {
                break;
            }
            if results.last().copied() != Some(cmd) {
                results.push(cmd);
            }
        }
    }

    if results.is_empty() {
        if let Some(c) = match_voice_command(q, listening) {
            results.push(c);
        }
    }

    results
}

fn process_voice_alternatives(alternatives: &[String]) -> Option<String> {
    if is_jarvis_speaking() || alternatives.is_empty() {
        return None;
    }

    let listening = MIC_LISTENING.load(Ordering::Relaxed);
    let mut heard_bare_wake = false;

    let prepared: Vec<(bool, String)> = alternatives
        .iter()
        .map(|raw| strip_wake_word(&normalize_voice_text(raw)))
        .collect();

    let wake_active = wake_window_active();
    let any_has_wake = prepared.iter().any(|(w, _)| *w);

    let mut chosen: Option<(Vec<&'static str>, String, bool)> = None;

    for (idx, raw) in alternatives.iter().enumerate() {
        let full = normalize_voice_text(raw);
        if is_self_echo(&full) {
            println!("[JARVIS VOICE] Ignored self-echo phrase: '{}'", full);
            return None;
        }
        let (has_wake, q) = prepared[idx].clone();
        if q.is_empty() {
            if has_wake {
                heard_bare_wake = true;
            }
            continue;
        }
        println!("[JARVIS VOICE RECOGNITION] Candidate #{}: '{}' | Command part: '{}'", idx, raw, q);
        let mut cmds = extract_commands_from_phrase(&q, listening);
        if cmds.is_empty() {
            cmds = extract_commands_from_phrase(&full, listening);
        }
        if !cmds.is_empty() {
            // Строгая защита от ложных срабатываний на фоновую речь, музыку, видео или разговоры в комнате:
            // Если пользователь не сказал "Джарвис" (и окно ожидания после "Джарвис" не активно),
            // отсекаем любые длинные или посторонние фразы, где есть лишние не-командные слова.
            let word_count = q.split_whitespace().count();
            if listening && !has_wake && !any_has_wake && !wake_active {
                // Команды громкости с числом длиннее ("уменьши громкость на 50 процентов") - даём им больше слов
                let max_allowed_words: usize = cmds
                    .iter()
                    .map(|c| if c.starts_with("vol_up") || c.starts_with("vol_down") || *c == "yt_last" { 6 } else { 3 })
                    .sum();
                if word_count > max_allowed_words {
                    ui_log(&format!("Пропущено (скажите «Джарвис» в начале): «{}»", raw));
                    println!(
                        "[JARVIS VOICE] Ignored background chatter without wake word ({} words for {} cmds): '{}'",
                        word_count,
                        cmds.len(),
                        raw
                    );
                    continue;
                }
            }

            match &chosen {
                None => {
                    chosen = Some((cmds, raw.clone(), has_wake));
                }
                Some((prev_cmds, _, prev_wake)) => {
                    // Если во 2-й или 3-й альтернативе Google распознал на 1 команду больше (например не проглотил 3-ю/4-ю команду)
                    // и при этом первая команда совпадает — берём более полный вариант!
                    let same_start = prev_cmds.first() == cmds.first();
                    // Другая альтернатива расслышала число громкости ("vol_up" -> "vol_up_50") - берём её
                    let refines_volume = idx <= 2
                        && cmds.len() == prev_cmds.len()
                        && prev_cmds.iter().zip(cmds.iter()).any(|(a, b)| (*a == "vol_up" || *a == "vol_down") && b.starts_with(a) && b.len() > a.len());
                    if (has_wake && !*prev_wake) || (idx <= 2 && same_start && cmds.len() > prev_cmds.len()) || refines_volume {
                        chosen = Some((cmds, raw.clone(), has_wake || *prev_wake));
                    }
                }
            }
        }
    }

    if let Some((cmds, chosen_raw, _)) = chosen {
        set_wake_window(false);
        let sig = cmds.join("+");
        if let Ok(mut lock) = LAST_VOICE_EXEC.lock() {
            if let Some((ref prev_sig, prev_time)) = *lock {
                let elapsed = prev_time.elapsed().as_millis();
                let cooldown = if prev_sig == &sig { 2200 } else { 1300 };
                if elapsed < cooldown {
                    println!(
                        "[JARVIS VOICE] Skipping duplicate/secondary voice command '{}' ({}ms after '{}')",
                        sig, elapsed, prev_sig
                    );
                    return None;
                }
            }
            *lock = Some((sig, std::time::Instant::now()));
        }
        ui_log(&format!("Команда: {}", cmds.join(" + ")));
        let owned_cmds: Vec<String> = cmds.into_iter().map(|s| s.to_string()).collect();
        execute_jarvis_commands_sequence(owned_cmds);
        return Some(chosen_raw);
    }

    if heard_bare_wake && listening {
        set_wake_window(true);
        println!("[JARVIS VOICE] Wake word heard, waiting for a command...");
        send_ui_js("(function(){var s=document.getElementById('statusSubtitle'); if(s) s.textContent='Слушаю, сэр. Какая команда?';})();".to_string());
        return Some(alternatives[0].clone());
    }

    // Не выводим в UI случайный фоновый шум - но если звали Джарвиса, показываем, что не поняли
    if listening && (any_has_wake || wake_active) {
        ui_log(&format!("Не понял команду: «{}»", alternatives[0]));
    }
    None
}

fn ui_log(text: &str) {
    send_ui_js(format!(
        "if (typeof addLog === 'function') addLog({}, false);",
        serde_json::to_string(text).unwrap_or_default()
    ));
}

#[allow(dead_code)]
fn process_voice_query(query: &str) {
    let alts = vec![query.to_string()];
    let _ = process_voice_alternatives(&alts);
}

fn parse_google_transcripts(raw_response: &str) -> Vec<String> {
    let mut out = Vec::new();
    for line in raw_response.lines() {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        if let Ok(resp) = serde_json::from_str::<GoogleResponse>(line) {
            if let Some(items) = resp.result {
                for item in items {
                    for alt in item.alternative {
                        let t = alt.transcript.trim();
                        if !t.is_empty() && !out.iter().any(|existing: &String| existing.eq_ignore_ascii_case(t)) {
                            out.push(t.to_string());
                        }
                    }
                }
            }
        }
    }
    out
}

fn recognize_speech_google(pcm_bytes: &[u8]) -> Vec<String> {
    if pcm_bytes.len() < 4000 {
        return Vec::new();
    }

    let url = "https://www.google.com/speech-api/v2/recognize?client=chromium&lang=ru-RU&maxResults=5&key=AIzaSyBOti4mM-6x9WDnZIjIeyEU21OpBXqWBgw&pFilter=0";

    // Stream directly via kernel pipe to curl with zero disk I/O
    let mut child = match Command::new("curl.exe")
        .creation_flags(CREATE_NO_WINDOW)
        .args([
            "-s",
            "--http1.1",
            "--no-buffer",
            "-X", "POST",
            url,
            "-H", "Content-Type: audio/l16; rate=16000",
            "--data-binary", "@-",
        ])
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .spawn()
    {
        Ok(c) => c,
        Err(_) => return Vec::new(),
    };

    if let Some(mut stdin) = child.stdin.take() {
        use std::io::Write;
        let _ = stdin.write_all(pcm_bytes);
    }

    let output = match child.wait_with_output() {
        Ok(o) => o,
        Err(_) => return Vec::new(),
    };
    let resp = String::from_utf8_lossy(&output.stdout);
    parse_google_transcripts(&resp)
}

fn resample_and_encode_to_16k_pcm(samples: &[f32], src_rate: u32) -> Vec<u8> {
    if samples.is_empty() {
        return Vec::new();
    }

    // 1. Remove DC offset
    let mean: f32 = samples.iter().copied().sum::<f32>() / (samples.len() as f32);

    // 2. Find peak amplitude for Automatic Gain Control (AGC)
    let mut peak: f32 = 0.0;
    for &s in samples {
        let a = (s - mean).abs();
        if a.is_finite() && a > peak {
            peak = a;
        }
    }

    // Normalize peak to 0.85 (clamped between 1.5x and 18.0x gain so quiet mics are boosted and loud mics never clip)
    let gain = if peak > 0.0005 {
        (0.85 / peak).clamp(1.5, 18.0)
    } else {
        4.0
    };

    let target_rate = 16000.0;
    let ratio = src_rate as f64 / target_rate;
    let target_len = (samples.len() as f64 / ratio) as usize;
    let mut pcm = Vec::with_capacity(target_len * 2);

    // 3. Linear interpolation resampling to 16kHz 16-bit PCM
    for i in 0..target_len {
        let pos = i as f64 * ratio;
        let idx = pos as usize;
        let frac = (pos - idx as f64) as f32;
        let s0 = samples.get(idx).copied().unwrap_or(0.0) - mean;
        let s1 = samples.get(idx + 1).copied().unwrap_or(s0 + mean) - mean;
        let interp = s0 + (s1 - s0) * frac;
        let sample = (interp * gain).clamp(-1.0, 1.0);
        let val = (sample * 32767.0) as i16;
        pcm.extend_from_slice(&val.to_le_bytes());
    }
    pcm
}

// Independent Per-Device Voice State with Pre-Speech Ring Buffer and Wall-Clock Pause Detection
struct DeviceVoiceState {
    in_speech: bool,
    speech_start: std::time::Instant,
    silence_start: Option<std::time::Instant>,
    speech_buffer: Vec<f32>,
    pre_buffer: VecDeque<Vec<f32>>,
    last_energy_send: std::time::Instant,
    // Уровень фонового шума (звук видео/музыки из колонок). Пороги речи
    // считаются относительно него, чтобы конец фразы ловился сразу, даже когда играет видео.
    noise_floor: f32,
}

fn start_all_microphones(proxy: EventLoopProxy<CustomEvent>, mic_active: Arc<AtomicBool>) {
    let host = cpal::default_host();
    let devices: Vec<_> = match host.input_devices() {
        Ok(devs) => devs.collect(),
        Err(e) => {
            eprintln!("[NATIVE MIC] Failed to query input devices: {}", e);
            return;
        }
    };

    if devices.is_empty() {
        eprintln!("[NATIVE MIC] No input devices found!");
        return;
    }

    let mut active_streams = Vec::new();

    for (_device_id, device) in devices.into_iter().enumerate() {
        let dev_name_lower = device.to_string().to_lowercase();
        if dev_name_lower.contains("стерео микшер")
            || dev_name_lower.contains("stereo mix")
            || dev_name_lower.contains("loopback")
            || dev_name_lower.contains("what u hear")
            || dev_name_lower.contains("cable output")
        {
            println!("[NATIVE MIC] Skipping loopback/mix device: '{}'", device);
            continue;
        }

        let default_config = match device.default_input_config() {
            Ok(c) => c,
            Err(_) => continue,
        };

        let sample_rate = default_config.sample_rate();
        let channels = default_config.channels() as usize;
        let sample_format = default_config.sample_format();
        let stream_config: cpal::StreamConfig = default_config.into();

        let dev_state = Arc::new(Mutex::new(DeviceVoiceState {
            in_speech: false,
            speech_start: std::time::Instant::now(),
            silence_start: None,
            speech_buffer: Vec::new(),
            pre_buffer: VecDeque::with_capacity(45),
            last_energy_send: std::time::Instant::now(),
            noise_floor: 0.0,
        }));
        let proxy_clone = proxy.clone();
        let mic_active_clone = mic_active.clone();

        let callback = move |data: &[f32]| {
            if !mic_active_clone.load(Ordering::Relaxed) || data.is_empty() {
                return;
            }

            if is_jarvis_speaking() {
                if let Ok(mut state) = dev_state.lock() {
                    state.in_speech = false;
                    state.silence_start = None;
                    state.speech_buffer.clear();
                    state.pre_buffer.clear();
                }
                return;
            }

            // Convert to mono
            let mono: Vec<f32> = if channels > 1 {
                data.chunks(channels).map(|c| c.iter().sum::<f32>() / channels as f32).collect()
            } else {
                data.to_vec()
            };

            // Calculate RMS energy (amplified by 4.0x) with NaN guard
            let rms = if mono.is_empty() {
                0.0
            } else {
                let sum: f32 = mono.iter().map(|&s| s * s * 16.0).sum();
                let val = (sum / mono.len() as f32).sqrt();
                if val.is_finite() && !val.is_nan() { val } else { 0.0 }
            };

            let mut state = dev_state.lock().unwrap();
            let now = std::time::Instant::now();

            let voice_start_threshold = 0.0052; // Повышенный порог старта речи (отсекает фоновый шум/мышь/клавиатуру)
            let voice_hold_threshold = 0.0022;  // Порог удержания речи

            if !state.in_speech {
                if rms > voice_start_threshold {
                    state.in_speech = true;
                    state.speech_start = now;
                    state.silence_start = None;
                    state.speech_buffer.clear();

                    // Prepend ~400ms rolling pre-buffer so first syllable is never clipped
                    while let Some(pre_chunk) = state.pre_buffer.pop_front() {
                        state.speech_buffer.extend_from_slice(&pre_chunk);
                    }
                    state.speech_buffer.extend_from_slice(&mono);

                    if now.duration_since(state.last_energy_send).as_millis() >= 60 {
                        state.last_energy_send = now;
                        proxy_clone.send_event(CustomEvent::VoiceEnergy(rms)).ok();
                    }
                } else {
                    if state.pre_buffer.len() >= 40 {
                        state.pre_buffer.pop_front();
                    }
                    state.pre_buffer.push_back(mono);
                }
            } else {
                state.speech_buffer.extend_from_slice(&mono);

                if rms > voice_hold_threshold {
                    state.silence_start = None;
                    if now.duration_since(state.last_energy_send).as_millis() >= 60 {
                        state.last_energy_send = now;
                        proxy_clone.send_event(CustomEvent::VoiceEnergy(rms)).ok();
                    }
                } else if state.silence_start.is_none() {
                    state.silence_start = Some(now);
                }

                // Быстрое и точное определение конца фразы:
                // Короткие команды (например "пауза", "поставь видео на паузу", до 1.8 сек) срабатывают уже через 280 мс тишины!
                // Серия из 3–4 команд (дольше 1.8 сек) ждёт 720 мс тишины после последнего слова.
                let speech_ms = now.duration_since(state.speech_start).as_millis();
                let needed_silence_ms: u128 = if speech_ms < 1900 {
                    280
                } else {
                    720
                };
                let silence_ms = state
                    .silence_start
                    .map(|t| now.duration_since(t).as_millis())
                    .unwrap_or(0);

                let max_samples = sample_rate as usize * 14; // до 14 секунд на серию из 3-4 команд
                if silence_ms >= needed_silence_ms || state.speech_buffer.len() >= max_samples {
                    state.in_speech = false;
                    state.silence_start = None;
                    state.pre_buffer.clear();

                    let collected = std::mem::take(&mut state.speech_buffer);
                    let rate = sample_rate;
                    drop(state);

                    // Accept even short snappy 1-word commands (>= 0.25s)
                    if collected.len() >= (rate as usize * 25 / 100) {
                        let proxy_worker = proxy_clone.clone();
                        std::thread::spawn(move || {
                            if is_jarvis_speaking() {
                                return;
                            }
                            let pcm = resample_and_encode_to_16k_pcm(&collected, rate);
                            let alternatives = recognize_speech_google(&pcm);
                            if !alternatives.is_empty() && !is_jarvis_speaking() {
                                println!("[NATIVE MIC] Recognized alternatives: {:?}", alternatives);
                                let was_listening = MIC_LISTENING.load(Ordering::Relaxed);
                                if let Some(chosen_text) = process_voice_alternatives(&alternatives) {
                                    if was_listening || MIC_LISTENING.load(Ordering::Relaxed) {
                                        proxy_worker.send_event(CustomEvent::VoiceHeard(chosen_text)).ok();
                                    }
                                }
                            }
                        });
                    }
                }
            }
        };

        let stream = match sample_format {
            cpal::SampleFormat::F32 => device.build_input_stream(
                stream_config,
                move |data: &[f32], _: &_| callback(data),
                |err| eprintln!("[NATIVE MIC] Stream error: {}", err),
                None,
            ),
            cpal::SampleFormat::I16 => device.build_input_stream(
                stream_config,
                move |data: &[i16], _: &_| {
                    let f32_data: Vec<f32> = data.iter().map(|&s| s as f32 / 32768.0).collect();
                    callback(&f32_data);
                },
                |err| eprintln!("[NATIVE MIC] Stream error: {}", err),
                None,
            ),
            _ => continue,
        };

        if let Ok(s) = stream {
            if s.play().is_ok() {
                println!("[NATIVE MIC] Active stream on device: '{}'", device);
                active_streams.push(s);
            }
        }
    }

    println!("[NATIVE MIC] Multi-device listener running with {} active mic streams.", active_streams.len());

    // Keep all microphone streams alive indefinitely in background
    loop {
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
}

/* ==========================================================
   WebView2 Runtime: если на ПК его нет - JARVIS сам скачивает
   официальный установщик Microsoft и ставит его тихо.
   ========================================================== */
fn webview2_runtime_installed() -> bool {
    // Официальный способ Microsoft: значение "pv" в ключе EdgeUpdate для WebView2 Runtime
    const GUID: &str = "{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}";
    let keys = [
        format!(r"HKLM\SOFTWARE\WOW6432Node\Microsoft\EdgeUpdate\Clients\{}", GUID),
        format!(r"HKLM\SOFTWARE\Microsoft\EdgeUpdate\Clients\{}", GUID),
        format!(r"HKCU\Software\Microsoft\EdgeUpdate\Clients\{}", GUID),
    ];
    for k in keys.iter() {
        if let Ok(out) = Command::new("reg.exe")
            .creation_flags(CREATE_NO_WINDOW)
            .args(["query", k.as_str(), "/v", "pv"])
            .output()
        {
            let txt = String::from_utf8_lossy(&out.stdout).to_string();
            if out.status.success() {
                if let Some(line) = txt.lines().find(|l| l.contains("pv")) {
                    let ver = line.split_whitespace().last().unwrap_or("");
                    if !ver.is_empty() && ver != "0.0.0.0" && ver.contains('.') {
                        return true;
                    }
                }
            }
        }
    }
    false
}

fn jarvis_msgbox(text: &str, flags: u32) -> i32 {
    use windows::Win32::UI::WindowsAndMessaging::{MessageBoxW, MESSAGEBOX_STYLE};
    let t: Vec<u16> = text.encode_utf16().chain(std::iter::once(0)).collect();
    let c: Vec<u16> = "JARVIS".encode_utf16().chain(std::iter::once(0)).collect();
    unsafe { MessageBoxW(None, PCWSTR(t.as_ptr()), PCWSTR(c.as_ptr()), MESSAGEBOX_STYLE(flags)).0 }
}

fn ensure_webview2_runtime() {
    if webview2_runtime_installed() {
        return;
    }
    println!("[JARVIS SETUP] WebView2 Runtime not found - downloading installer...");
    let setup = std::env::temp_dir().join("MicrosoftEdgeWebview2Setup.exe");
    let url = "https://go.microsoft.com/fwlink/p/?LinkId=2124703";
    let setup_str = setup.to_string_lossy().to_string();
    // 1) curl.exe есть в Windows 10/11; 2) запасной вариант - PowerShell
    let mut downloaded = Command::new("curl.exe")
        .creation_flags(CREATE_NO_WINDOW)
        .args(["-L", "-s", "-o", &setup_str, url])
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
        && setup.exists();
    if !downloaded {
        let ps = format!(
            "[Net.ServicePointManager]::SecurityProtocol='Tls12'; Invoke-WebRequest -UseBasicParsing -Uri '{}' -OutFile '{}'",
            url, setup_str
        );
        downloaded = Command::new("powershell")
            .creation_flags(CREATE_NO_WINDOW)
            .args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-Command", &ps])
            .status()
            .map(|s| s.success())
            .unwrap_or(false)
            && setup.exists();
    }
    if downloaded {
        let _ = Command::new(&setup)
            .creation_flags(CREATE_NO_WINDOW)
            .args(["/silent", "/install"])
            .status();
        let _ = fs::remove_file(&setup);
    }
    if !webview2_runtime_installed() {
        jarvis_msgbox(
            "Не удалось автоматически установить Microsoft WebView2.\nПроверьте интернет или установите \"Microsoft Edge WebView2 Runtime\" вручную с сайта Microsoft, затем запустите JARVIS снова.",
            0x10, // MB_ICONERROR
        );
        std::process::exit(1);
    }
    println!("[JARVIS SETUP] WebView2 Runtime installed.");
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    ensure_webview2_runtime();
    println!("========================================================");
    println!("       JARVIS ASSISTANT (RUST HIGH-PERF EDITION)      ");
    println!("========================================================");

    init_audio_cache();
    start_uia_prewarm();
    start_foreground_tracker();
    start_youtube_tracker();
    let initial_tg_path = load_telegram_path_from_disk();
    if let Ok(mut lock) = TELEGRAM_PATH.lock() {
        *lock = Some(initial_tg_path);
    }
    let initial_sc_path = load_screenshot_path_from_disk();
    if let Ok(mut lock) = SCREENSHOT_PATH.lock() {
        *lock = Some(initial_sc_path);
    }

    let event_loop = EventLoopBuilder::<CustomEvent>::with_user_event().build();
    let window = WindowBuilder::new()
        .with_title("JARVIS ASSISTANT // N.E.X.U.S RUST EDITION")
        .with_inner_size(LogicalSize::new(1060.0, 680.0))
        .with_min_inner_size(LogicalSize::new(940.0, 580.0))
        // Окно создаётся скрытым и с тёмным фоном - показываем его только когда
        // интерфейс уже отрисован (событие "init"), поэтому нет белой вспышки.
        .with_visible(false)
        .with_background_color((3, 6, 18, 255))
        .build(&event_loop)?;

    let hwnd = HWND(window.hwnd() as _);
    unsafe {
        let _ = SetWindowSubclass(hwnd, Some(jarvis_wnd_subclass_proc), 1001, 0);
        println!("[JARVIS WIN32] Subclassed window HWND {:?} for instant taskbar restore", hwnd);
    }

    let mic_active = Arc::new(AtomicBool::new(true));
    let mic_active_clone = mic_active.clone();

    let proxy = event_loop.create_proxy();
    let proxy_mic = proxy.clone();
    let proxy_ipc = proxy.clone();
    if let Ok(mut lock) = UI_PROXY.lock() {
        *lock = Some(proxy.clone());
    }

    std::thread::spawn(move || {
        start_all_microphones(proxy_mic, mic_active_clone);
    });

    // Запасной вариант: если интерфейс почему-то не прислал "init", показать окно через 4 с
    {
        let proxy_show = proxy.clone();
        std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_millis(4000));
            let _ = proxy_show.send_event(CustomEvent::ShowMainWindow);
        });
    }

    let _webview = WebViewBuilder::new()
        .with_background_color((3, 6, 18, 255))
        .with_html(HTML_CONTENT)
        .with_permission_handler(|_| PermissionResponse::Allow)
        .with_ipc_handler(move |req| {
            let body = req.body();
            if let Ok(msg) = serde_json::from_str::<IpcMessage>(body) {
                match msg.action.as_str() {
                    "init" => {
                        println!("[RUST ENGINE] UI initialized, playing greeting...");
                        let _ = proxy_ipc.send_event(CustomEvent::ShowMainWindow);
                        play_jarvis_audio("greeting");
                        // Push saved telegram path to UI
                        let cur_path = load_telegram_path_from_disk();
                        if let Ok(mut lock) = TELEGRAM_PATH.lock() {
                            *lock = Some(cur_path.clone());
                        }
                        let js = format!("if (window.onTelegramPathLoaded) window.onTelegramPathLoaded({});", serde_json::to_string(&cur_path).unwrap_or_default());
                        let _ = proxy_ipc.send_event(CustomEvent::EvalJs(js));
                        // Push saved screenshot path to UI
                        let sc_path = load_screenshot_path_from_disk();
                        if let Ok(mut lock) = SCREENSHOT_PATH.lock() {
                            *lock = Some(sc_path.clone());
                        }
                        let js_sc = format!("if (window.onScreenshotPathLoaded) window.onScreenshotPathLoaded({});", serde_json::to_string(&sc_path).unwrap_or_default());
                        let _ = proxy_ipc.send_event(CustomEvent::EvalJs(js_sc));
                        // Push saved timezone to UI
                        let _ = proxy_ipc.send_event(CustomEvent::EvalJs(timezone_ui_js()));
                        // Pre-warm system analysis data in background
                        push_system_info_to_ui();
                    }
                    "get_telegram_path" => {
                        let cur_path = load_telegram_path_from_disk();
                        if let Ok(mut lock) = TELEGRAM_PATH.lock() {
                            *lock = Some(cur_path.clone());
                        }
                        let js = format!("if (window.onTelegramPathLoaded) window.onTelegramPathLoaded({});", serde_json::to_string(&cur_path).unwrap_or_default());
                        let _ = proxy_ipc.send_event(CustomEvent::EvalJs(js));
                        let sc_path = load_screenshot_path_from_disk();
                        if let Ok(mut lock) = SCREENSHOT_PATH.lock() {
                            *lock = Some(sc_path.clone());
                        }
                        let js_sc = format!("if (window.onScreenshotPathLoaded) window.onScreenshotPathLoaded({});", serde_json::to_string(&sc_path).unwrap_or_default());
                        let _ = proxy_ipc.send_event(CustomEvent::EvalJs(js_sc));
                        // Push saved timezone to UI
                        let _ = proxy_ipc.send_event(CustomEvent::EvalJs(timezone_ui_js()));
                        // Pre-warm system analysis data in background
                        push_system_info_to_ui();
                    }
                    "save_timezone" => {
                        if let Some(tz) = msg.path {
                            let name = msg.text.unwrap_or_default();
                            save_timezone_to_disk(&tz, &name);
                        }
                    }
                    "save_telegram_path" => {
                        if let Some(p) = msg.path {
                            save_telegram_path_to_disk(&p);
                            println!("[RUST ENGINE] Telegram path permanently saved: {}", p);
                            let js = format!("if (window.onTelegramPathSaved) window.onTelegramPathSaved({});", serde_json::to_string(&p).unwrap_or_default());
                            let _ = proxy_ipc.send_event(CustomEvent::EvalJs(js));
                        }
                    }
                    "save_screenshot_path" => {
                        if let Some(p) = msg.path {
                            save_screenshot_path_to_disk(&p);
                            println!("[RUST ENGINE] Screenshot path permanently saved: {}", p);
                            let js = format!("if (window.onScreenshotPathSaved) window.onScreenshotPathSaved({});", serde_json::to_string(&p).unwrap_or_default());
                            let _ = proxy_ipc.send_event(CustomEvent::EvalJs(js));
                        }
                    }
                    "browse_screenshot_path" => {
                        std::thread::spawn(|| {
                            let script = r#"Add-Type -AssemblyName System.Windows.Forms
$dlg = New-Object System.Windows.Forms.FolderBrowserDialog
$dlg.Description = 'Выберите папку для сохранения скриншотов Джарвиса'
$dlg.ShowNewFolderButton = $true
if ($dlg.ShowDialog() -eq [System.Windows.Forms.DialogResult]::OK) {
    [Console]::OutputEncoding = [Text.Encoding]::UTF8
    [Console]::Out.WriteLine($dlg.SelectedPath)
}"#;
                            if let Ok(out) = Command::new("powershell.exe")
                                .creation_flags(CREATE_NO_WINDOW)
                                .args(["-NoProfile", "-STA", "-ExecutionPolicy", "Bypass", "-Command", script])
                                .output()
                            {
                                let selected = String::from_utf8_lossy(&out.stdout).trim().to_string();
                                if !selected.is_empty() {
                                    save_screenshot_path_to_disk(&selected);
                                    let js = format!(
                                        "if (window.onScreenshotPathSaved) window.onScreenshotPathSaved({});",
                                        serde_json::to_string(&selected).unwrap_or_default()
                                    );
                                    send_ui_js(js);
                                }
                            }
                        });
                    }
                    "open_screenshot_folder" => {
                        let p = {
                            if let Ok(lock) = SCREENSHOT_PATH.lock() {
                                lock.clone().unwrap_or_else(load_screenshot_path_from_disk)
                            } else {
                                load_screenshot_path_from_disk()
                            }
                        };
                        let clean = clean_path_str(&p);
                        let pb = PathBuf::from(&clean);
                        let dir = if clean.to_lowercase().ends_with(".png") || clean.to_lowercase().ends_with(".jpg") || clean.to_lowercase().ends_with(".bmp") {
                            pb.parent().map(|d| d.to_path_buf()).unwrap_or(pb)
                        } else {
                            pb
                        };
                        let _ = fs::create_dir_all(&dir);
                        shell_open(&dir.to_string_lossy());
                    }
                    "get_sysinfo" => {
                        push_system_info_to_ui();
                    }
                    "stop_sysinfo" => {
                        stop_sysmon();
                    }
                    "exec" => {
                        if let Some(cmd) = msg.cmd {
                            execute_jarvis_command(&cmd);
                        }
                    }
                    "voice_query" => {
                        let mut list: Vec<String> = Vec::new();
                        if let Some(txt) = msg.text {
                            list.push(txt);
                        }
                        if let Some(alts) = msg.alts {
                            for a in alts {
                                if !a.trim().is_empty() && !list.iter().any(|x| x.eq_ignore_ascii_case(&a)) {
                                    list.push(a);
                                }
                            }
                        }
                        if !list.is_empty() {
                            let _ = process_voice_alternatives(&list);
                        }
                    }
                    "mic_toggle" => {
                        let active = msg.enabled.unwrap_or(true);
                        MIC_LISTENING.store(active, Ordering::Relaxed);
                        play_jarvis_audio(if active { "mic_on" } else { "mic_off" });
                        println!("[RUST ENGINE] Microphone toggled: active={}", active);
                    }
                    _ => (),
                }
            }
        })
        .build(&window)?;

    let webview = Arc::new(_webview);
    let webview_events = webview.clone();
    let mut main_window_shown = false;

    event_loop.run(move |event, _, control_flow| {
        *control_flow = ControlFlow::Wait;

        match event {
            Event::NewEvents(StartCause::Init) => {
                println!("[RUST ENGINE] Application event loop running.");
            }
            Event::UserEvent(CustomEvent::VoiceEnergy(energy)) => {
                let is_min = unsafe {
                    if let Some(hwnd) = FindWindowW(None, w!("JARVIS ASSISTANT // N.E.X.U.S RUST EDITION")).ok() {
                        IsIconic(hwnd).as_bool()
                    } else {
                        false
                    }
                };
                if !is_min && energy.is_finite() && !energy.is_nan() && energy > 0.0001 {
                    let js = format!("if (window.onMicEnergy) window.onMicEnergy({:.4});", energy);
                    let _ = webview_events.evaluate_script(&js);
                }
            }
            Event::UserEvent(CustomEvent::VoiceHeard(text)) => {
                println!("[JARVIS UI] Updating UI with voice query: {}", text);
                let js = format!("if (window.onVoiceHeard) window.onVoiceHeard({});", serde_json::to_string(&text).unwrap_or_default());
                let _ = webview_events.evaluate_script(&js);
            }
            Event::UserEvent(CustomEvent::EvalJs(js)) => {
                let _ = webview_events.evaluate_script(&js);
            }
            Event::UserEvent(CustomEvent::ShowMainWindow) => {
                if !main_window_shown {
                    main_window_shown = true;
                    window.set_visible(true);
                    window.set_focus();
                    println!("[RUST ENGINE] Main window shown (UI ready).");
                }
            }
            Event::WindowEvent {
                event: WindowEvent::CloseRequested,
                ..
            } => {
                println!("[RUST ENGINE] Window close requested, exiting cleanly.");
                *control_flow = ControlFlow::Exit;
            }
            _ => (),
        }
    });
}
/* ==========================================================
   «ОТКРОЙ ВИДЕО» — последнее видео с YouTube + место, где остановился.
   1) Фоновый трекер раз в 2 с читает медиа-сессии Windows (SMTC) от браузеров:
      название ролика и текущую позицию. Сохраняет в %APPDATA%\jarvis_youtube_state.json.
   2) По команде читает историю браузеров (Chrome, Edge, Яндекс, Brave, Opera, Vivaldi),
      берёт ТОЛЬКО ролики YouTube (watch / shorts / youtu.be, без music.youtube.com),
      выбирает последний, подставляет сохранённый тайминг (&t=...s) и открывает.
   ========================================================== */
#[derive(serde::Serialize, Deserialize, Clone, Debug)]
struct YtSample {
    title: String,
    pos_sec: u64,
    seen_unix: u64,
}

static YT_SAMPLES: Mutex<Vec<YtSample>> = Mutex::new(Vec::new());

fn unix_now_secs() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn yt_state_path() -> PathBuf {
    if let Ok(appdata) = std::env::var("APPDATA") {
        return PathBuf::from(appdata).join("jarvis_youtube_state.json");
    }
    std::env::temp_dir().join("jarvis_youtube_state.json")
}

fn yt_norm_title(t: &str) -> String {
    let mut s = t.to_lowercase().replace('ё', "е");
    // "(3) Название - YouTube" -> "название"
    if s.starts_with('(') {
        if let Some(p) = s.find(')') {
            s = s[p + 1..].to_string();
        }
    }
    for suf in [" - youtube", " – youtube", " — youtube"] {
        if let Some(p) = s.rfind(suf) {
            s.truncate(p);
        }
    }
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn yt_load_samples() {
    if let Ok(txt) = fs::read_to_string(yt_state_path()) {
        if let Ok(v) = serde_json::from_str::<Vec<YtSample>>(&txt) {
            if let Ok(mut lock) = YT_SAMPLES.lock() {
                *lock = v;
            }
        }
    }
}

fn yt_save_samples(v: &[YtSample]) {
    if let Ok(txt) = serde_json::to_string(v) {
        let _ = fs::write(yt_state_path(), txt);
    }
}

fn is_browser_app_id(id: &str) -> bool {
    let id = id.to_lowercase();
    ["chrome", "msedge", "edge", "yandex", "browser", "brave", "opera", "vivaldi", "firefox", "chromium"]
        .iter()
        .any(|b| id.contains(b))
}

// Один опрос медиа-сессий: обновляет позицию играющего/стоящего на паузе ролика в браузере.
fn yt_poll_once() -> windows::core::Result<()> {
    use windows::Media::Control::{
        GlobalSystemMediaTransportControlsSessionManager as Manager,
        GlobalSystemMediaTransportControlsSessionPlaybackStatus as Status,
    };
    let manager = Manager::RequestAsync()?.get()?;
    let sessions = manager.GetSessions()?;
    let now = unix_now_secs();
    let mut changed = false;
    for i in 0..sessions.Size()? {
        let session = sessions.GetAt(i)?;
        let app = session.SourceAppUserModelId().map(|s| s.to_string()).unwrap_or_default();
        if !is_browser_app_id(&app) {
            continue;
        }
        let title = session
            .TryGetMediaPropertiesAsync()
            .and_then(|op| op.get())
            .and_then(|p| p.Title())
            .map(|t| t.to_string())
            .unwrap_or_default();
        let title = yt_norm_title(&title);
        if title.chars().count() < 2 {
            continue;
        }
        let status = session.GetPlaybackInfo().and_then(|p| p.PlaybackStatus()).unwrap_or(Status::Closed);
        if status != Status::Playing && status != Status::Paused {
            continue;
        }
        let mut pos_sec: u64 = 0;
        if let Ok(tl) = session.GetTimelineProperties() {
            let pos_100ns = tl.Position().map(|p| p.Duration).unwrap_or(0).max(0) as u64;
            let mut pos = pos_100ns / 10_000_000;
            // Браузер обновляет позицию не каждую секунду - досчитываем время с последнего обновления
            if status == Status::Playing {
                if let Ok(upd) = tl.LastUpdatedTime() {
                    let upd_unix = (upd.UniversalTime / 10_000_000).saturating_sub(11_644_473_600) as u64;
                    if upd_unix > 0 && now >= upd_unix && now - upd_unix < 6 * 3600 {
                        pos += now - upd_unix;
                    }
                }
                let end = tl.EndTime().map(|e| e.Duration).unwrap_or(0).max(0) as u64 / 10_000_000;
                if end > 0 && pos > end {
                    pos = end;
                }
            }
            pos_sec = pos;
        }
        if let Ok(mut lock) = YT_SAMPLES.lock() {
            lock.retain(|s| s.title != title);
            lock.push(YtSample { title: title.clone(), pos_sec, seen_unix: now });
            if lock.len() > 40 {
                let drop_n = lock.len() - 40;
                lock.drain(0..drop_n);
            }
            changed = true;
        }
    }
    if changed {
        if let Ok(lock) = YT_SAMPLES.lock() {
            yt_save_samples(&lock);
        }
    }
    Ok(())
}

fn start_youtube_tracker() {
    yt_load_samples();
    std::thread::spawn(|| {
        unsafe {
            use windows::Win32::System::Com::{CoInitializeEx, COINIT_MULTITHREADED};
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        }
        loop {
            let _ = yt_poll_once();
            std::thread::sleep(std::time::Duration::from_millis(2000));
        }
    });
}

struct YtHistoryEntry {
    url: String,
    title: String,
    visit_unix: u64,
}

fn browser_history_files() -> Vec<PathBuf> {
    let mut roots: Vec<PathBuf> = Vec::new();
    if let Ok(local) = std::env::var("LOCALAPPDATA") {
        let l = PathBuf::from(local);
        for p in [
            r"Google\Chrome\User Data",
            r"Microsoft\Edge\User Data",
            r"Yandex\YandexBrowser\User Data",
            r"BraveSoftware\Brave-Browser\User Data",
            r"Vivaldi\User Data",
            r"Chromium\User Data",
        ] {
            roots.push(l.join(p));
        }
    }
    let mut files = Vec::new();
    for root in roots {
        if let Ok(rd) = fs::read_dir(&root) {
            for e in rd.flatten() {
                let h = e.path().join("History");
                if h.is_file() {
                    files.push(h);
                }
            }
        }
    }
    if let Ok(roaming) = std::env::var("APPDATA") {
        let r = PathBuf::from(roaming);
        for p in [r"Opera Software\Opera Stable", r"Opera Software\Opera GX Stable"] {
            for cand in [r.join(p).join("History"), r.join(p).join("Default").join("History")] {
                if cand.is_file() {
                    files.push(cand);
                }
            }
        }
    }
    files
}

fn is_youtube_video_url(url: &str) -> bool {
    let u = url.to_lowercase();
    if u.contains("music.youtube.com") {
        return false;
    }
    (u.contains("youtube.com/watch") && u.contains("v=")) || u.contains("youtube.com/shorts/") || u.contains("youtu.be/")
}

fn read_youtube_history() -> Vec<YtHistoryEntry> {
    let mut out = Vec::new();
    let tmp_dir = std::env::temp_dir();
    for (idx, hist) in browser_history_files().iter().enumerate() {
        let copy = tmp_dir.join(format!("jarvis_hist_{}.db", idx));
        if fs::copy(hist, &copy).is_err() {
            continue;
        }
        let conn = match rusqlite::Connection::open_with_flags(&copy, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY) {
            Ok(c) => c,
            Err(_) => continue,
        };
        let sql = "SELECT url, title, last_visit_time FROM urls \
                   WHERE (url LIKE '%youtube.com/watch%' OR url LIKE '%youtube.com/shorts/%' OR url LIKE '%youtu.be/%') \
                   AND url NOT LIKE '%music.youtube.com%' ORDER BY last_visit_time DESC LIMIT 60";
        if let Ok(mut st) = conn.prepare(sql) {
            let rows = st.query_map([], |r| {
                Ok((r.get::<_, String>(0)?, r.get::<_, String>(1).unwrap_or_default(), r.get::<_, i64>(2).unwrap_or(0)))
            });
            if let Ok(rows) = rows {
                for (url, title, t) in rows.flatten() {
                    if !is_youtube_video_url(&url) {
                        continue;
                    }
                    // Chrome: микросекунды с 1601 года
                    let visit_unix = ((t.max(0) as u64) / 1_000_000).saturating_sub(11_644_473_600);
                    out.push(YtHistoryEntry { url, title, visit_unix });
                }
            }
        }
        drop(conn);
        let _ = fs::remove_file(&copy);
    }
    out.sort_by(|a, b| b.visit_unix.cmp(&a.visit_unix));
    out
}

fn url_with_time(url: &str, pos_sec: u64) -> String {
    // убираем старый тайминг
    let mut base = url.to_string();
    if let Some(qpos) = base.find('?') {
        let (head, query) = base.split_at(qpos + 1);
        let kept: Vec<&str> = query.split('&').filter(|kv| !kv.starts_with("t=") && !kv.is_empty()).collect();
        base = if kept.is_empty() { head.trim_end_matches('?').to_string() } else { format!("{}{}", head, kept.join("&")) };
    }
    if pos_sec < 5 || base.to_lowercase().contains("/shorts/") {
        return base;
    }
    let sep = if base.contains('?') { '&' } else { '?' };
    format!("{}{}t={}s", base, sep, pos_sec)
}

fn open_last_youtube_video() {
    let history = read_youtube_history();
    let samples: Vec<YtSample> = YT_SAMPLES.lock().map(|l| l.clone()).unwrap_or_default();

    // Сопоставляем ролики из истории с тем, что реально играло (по названию)
    let find_sample = |title: &str| -> Option<YtSample> {
        let nt = yt_norm_title(title);
        if nt.chars().count() < 2 {
            return None;
        }
        samples
            .iter()
            .filter(|s| nt == s.title || nt.contains(&s.title) || s.title.contains(&nt))
            .max_by_key(|s| s.seen_unix)
            .cloned()
    };

    // 1) Самое свежее из того, что играло и есть в истории YouTube
    let mut best: Option<(&YtHistoryEntry, u64, u64)> = None; // (entry, pos, last_seen)
    for e in history.iter().take(60) {
        let seen = e.visit_unix;
        let (pos, when) = match find_sample(&e.title) {
            Some(s) => (s.pos_sec, s.seen_unix.max(seen)),
            None => (0, seen),
        };
        if best.map(|b| when > b.2).unwrap_or(true) {
            best = Some((e, pos, when));
        }
    }

    if let Some((entry, pos, _)) = best {
        let url = url_with_time(&entry.url, pos);
        println!("[JARVIS YT] Opening last YouTube video: {} (pos {}s)", url, pos);
        open_google_chrome(&url);
        return;
    }

    // 2) Истории нет - ищем на YouTube по названию последнего ролика
    if let Some(s) = samples.iter().max_by_key(|s| s.seen_unix) {
        let q: String = s.title.chars().map(|c| if c.is_alphanumeric() { c.to_string() } else { "+".to_string() }).collect();
        open_google_chrome(&format!("https://www.youtube.com/results?search_query={}", q));
        return;
    }
    println!("[JARVIS YT] No YouTube history found - opening YouTube.");
    open_google_chrome("https://www.youtube.com");
}

// Мгновенное изменение системной громкости (основное устройство вывода) на delta (0.5 = 50%)
fn change_system_volume(delta: f32) -> bool {
    use windows::Win32::Media::Audio::Endpoints::IAudioEndpointVolume;
    use windows::Win32::Media::Audio::{eConsole, eRender, IMMDeviceEnumerator, MMDeviceEnumerator};
    use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CLSCTX_ALL, COINIT_MULTITHREADED};
    let run = || -> windows::core::Result<()> {
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            let enumerator: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
            let device = enumerator.GetDefaultAudioEndpoint(eRender, eConsole)?;
            let ep: IAudioEndpointVolume = device.Activate(CLSCTX_ALL, None)?;
            let cur = ep.GetMasterVolumeLevelScalar()?;
            let new = (cur + delta).clamp(0.0, 1.0);
            if delta > 0.0 {
                let _ = ep.SetMute(false, std::ptr::null());
            }
            ep.SetMasterVolumeLevelScalar(new, std::ptr::null())?;
            println!("[JARVIS VOLUME] {:.0}% -> {:.0}%", cur * 100.0, new * 100.0);
        }
        Ok(())
    };
    run().is_ok()
}
