use std::collections::HashMap;

use sysinfo::{
    CpuRefreshKind, MemoryRefreshKind, ProcessRefreshKind, ProcessesToUpdate, System, UpdateKind,
};

use crate::models::{ProcessUsageItem, SystemResourceSnapshot};
use crate::providers::now_iso;

const TOP_PROCESS_LIMIT: usize = 6;

#[derive(Debug, Clone)]
pub struct RawProcessSample {
    pub pid: u32,
    pub name: String,
    pub exe_path: Option<String>,
    /// Raw sysinfo CPU percentage (0 .. 100 * logical_cores)
    pub raw_cpu_percent: f32,
    pub memory_bytes: u64,
}

#[derive(Debug, Clone)]
struct ProcessClass {
    key: String,
    display_name: String,
    is_ai_assistant: bool,
    is_self: bool,
}

fn strip_exe_suffix(name: &str) -> &str {
    name.strip_suffix(".exe")
        .or_else(|| name.strip_suffix(".EXE"))
        .or_else(|| name.strip_suffix(".app"))
        .unwrap_or(name)
}

fn classify_process(raw_name: &str, exe_path: Option<&str>, is_self: bool) -> Option<ProcessClass> {
    let trimmed = raw_name.trim();
    if trimmed.is_empty() {
        return None;
    }
    let stem = strip_exe_suffix(trimmed);
    let lower = stem.to_lowercase();

    // Filter out OS pseudo idle entries
    if lower == "system idle process" || lower == "idle" {
        return None;
    }

    let exe_lower = exe_path.unwrap_or("").to_lowercase();

    if is_self || lower == "ai-usage-popup" || lower.starts_with("team-kangin-ai-assistants") {
        return Some(ProcessClass {
            key: "team-kangin-popup".to_string(),
            display_name: "강인T 조교실".to_string(),
            is_ai_assistant: true,
            is_self: true,
        });
    }

    // AI Coding Assistants & Local LLM Runtimes
    if lower == "claude" || lower == "claude-code" {
        return Some(ProcessClass {
            key: "claude".to_string(),
            display_name: "Claude Code".to_string(),
            is_ai_assistant: true,
            is_self: false,
        });
    }
    if lower == "codex" || lower.starts_with("codex-") {
        return Some(ProcessClass {
            key: "codex".to_string(),
            display_name: "OpenAI Codex".to_string(),
            is_ai_assistant: true,
            is_self: false,
        });
    }
    if lower == "antigravity" {
        return Some(ProcessClass {
            key: "antigravity".to_string(),
            display_name: "Antigravity".to_string(),
            is_ai_assistant: true,
            is_self: false,
        });
    }
    if lower == "agy" {
        return Some(ProcessClass {
            key: "agy".to_string(),
            display_name: "Antigravity CLI".to_string(),
            is_ai_assistant: true,
            is_self: false,
        });
    }
    if lower.starts_with("language_server")
        && (exe_lower.contains("antigravity")
            || exe_lower.contains("gemini")
            || exe_lower.contains("codeium"))
    {
        return Some(ProcessClass {
            key: "antigravity-ls".to_string(),
            display_name: "Antigravity 엔진".to_string(),
            is_ai_assistant: true,
            is_self: false,
        });
    }
    if lower == "gemini" {
        return Some(ProcessClass {
            key: "gemini".to_string(),
            display_name: "Gemini CLI".to_string(),
            is_ai_assistant: true,
            is_self: false,
        });
    }
    if lower == "grok" {
        return Some(ProcessClass {
            key: "grok".to_string(),
            display_name: "Grok CLI".to_string(),
            is_ai_assistant: true,
            is_self: false,
        });
    }
    if lower.starts_with("copilot") || lower.contains("github.copilot") {
        return Some(ProcessClass {
            key: "copilot".to_string(),
            display_name: "GitHub Copilot".to_string(),
            is_ai_assistant: true,
            is_self: false,
        });
    }
    if lower == "cursor" {
        return Some(ProcessClass {
            key: "cursor".to_string(),
            display_name: "Cursor".to_string(),
            is_ai_assistant: true,
            is_self: false,
        });
    }
    if lower == "ollama" || lower.starts_with("ollama_") || lower.starts_with("ollama-") {
        return Some(ProcessClass {
            key: "ollama".to_string(),
            display_name: "Ollama".to_string(),
            is_ai_assistant: true,
            is_self: false,
        });
    }
    if lower == "lm studio" || lower == "lm-studio" {
        return Some(ProcessClass {
            key: "lm-studio".to_string(),
            display_name: "LM Studio".to_string(),
            is_ai_assistant: true,
            is_self: false,
        });
    }
    if lower == "chatgpt" {
        return Some(ProcessClass {
            key: "chatgpt".to_string(),
            display_name: "ChatGPT".to_string(),
            is_ai_assistant: true,
            is_self: false,
        });
    }

    // Friendly names for common Windows / developer apps
    let friendly = match lower.as_str() {
        "chrome" => Some("Chrome"),
        "msedge" => Some("Edge"),
        "msedgewebview2" => Some("WebView2"),
        "firefox" => Some("Firefox"),
        "whale" => Some("네이버 웨일"),
        "brave" => Some("Brave"),
        "code" => Some("VS Code"),
        "devenv" => Some("Visual Studio"),
        "idea64" => Some("IntelliJ IDEA"),
        "node" => Some("Node.js"),
        "bun" => Some("Bun"),
        "deno" => Some("Deno"),
        "python" | "python3" | "pythonw" => Some("Python"),
        "cargo" => Some("Cargo"),
        "rustc" => Some("rustc"),
        "rust-analyzer" => Some("rust-analyzer"),
        "pwsh" | "powershell" => Some("PowerShell"),
        "windowsterminal" => Some("Windows Terminal"),
        "cmd" => Some("명령 프롬프트"),
        "explorer" => Some("Windows 탐색기"),
        "dwm" => Some("창 관리자 (DWM)"),
        "taskmgr" => Some("작업 관리자"),
        "svchost" => Some("Windows 서비스"),
        "msmpeng" => Some("Windows Defender"),
        "vmmem" | "vmmemwsl" => Some("WSL2 (vmmem)"),
        "com.docker.backend" | "docker desktop" | "docker" => Some("Docker"),
        "discord" => Some("Discord"),
        "kakaotalk" => Some("카카오톡"),
        "slack" => Some("Slack"),
        "notion" => Some("Notion"),
        "obs64" => Some("OBS Studio"),
        _ => None,
    };

    Some(ProcessClass {
        key: lower,
        display_name: friendly.unwrap_or(stem).to_string(),
        is_ai_assistant: false,
        is_self: false,
    })
}

fn round_one_decimal(v: f64) -> f64 {
    (v * 10.0).round() / 10.0
}

pub struct AggregatedProcesses {
    pub total_processes: u32,
    pub ai_cpu_percent: f64,
    pub ai_memory_bytes: u64,
    pub top_cpu: Vec<ProcessUsageItem>,
    pub top_mem: Vec<ProcessUsageItem>,
    pub ai_list: Vec<ProcessUsageItem>,
}

pub fn aggregate_process_samples(
    samples: &[RawProcessSample],
    logical_cores: u32,
    total_memory_bytes: u64,
    self_pid: u32,
) -> AggregatedProcesses {
    let cores = logical_cores.max(1) as f64;
    let total_mem = total_memory_bytes.max(1) as f64;

    let mut grouped: HashMap<String, ProcessUsageItem> = HashMap::new();
    let mut valid_count: u32 = 0;

    for s in samples {
        if s.pid == 0 {
            continue;
        }
        let is_self = self_pid > 0 && s.pid == self_pid;
        let Some(cls) = classify_process(&s.name, s.exe_path.as_deref(), is_self) else {
            continue;
        };
        valid_count += 1;

        let norm_cpu = ((s.raw_cpu_percent as f64) / cores).clamp(0.0, 100.0);

        let entry = grouped
            .entry(cls.key.clone())
            .or_insert_with(|| ProcessUsageItem {
                key: cls.key,
                display_name: cls.display_name,
                raw_name: s.name.clone(),
                process_count: 0,
                cpu_percent: 0.0,
                memory_bytes: 0,
                memory_percent: 0.0,
                is_ai_assistant: cls.is_ai_assistant,
                is_self: cls.is_self,
            });

        entry.process_count += 1;
        entry.cpu_percent = (entry.cpu_percent + norm_cpu).clamp(0.0, 100.0);
        entry.memory_bytes = entry.memory_bytes.saturating_add(s.memory_bytes);
        if cls.is_ai_assistant {
            entry.is_ai_assistant = true;
        }
        if cls.is_self {
            entry.is_self = true;
        }
    }

    let mut items: Vec<ProcessUsageItem> = grouped
        .into_values()
        .filter(|item| item.memory_bytes > 0 || item.cpu_percent > 0.0 || item.is_ai_assistant)
        .map(|mut item| {
            item.cpu_percent = round_one_decimal(item.cpu_percent);
            item.memory_percent = round_one_decimal(
                ((item.memory_bytes as f64 / total_mem) * 100.0).clamp(0.0, 100.0),
            );
            item
        })
        .collect();

    let mut ai_cpu_sum = 0.0;
    let mut ai_mem_sum: u64 = 0;
    for item in &items {
        if item.is_ai_assistant {
            ai_cpu_sum += item.cpu_percent;
            ai_mem_sum = ai_mem_sum.saturating_add(item.memory_bytes);
        }
    }

    // 1) Top by CPU% (tie-break by memory)
    items.sort_by(|a, b| {
        b.cpu_percent
            .partial_cmp(&a.cpu_percent)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| b.memory_bytes.cmp(&a.memory_bytes))
    });
    let top_cpu: Vec<ProcessUsageItem> = items.iter().take(TOP_PROCESS_LIMIT).cloned().collect();

    // 2) Active AI Assistant processes (sorted by CPU% then memory)
    let ai_list: Vec<ProcessUsageItem> = items
        .iter()
        .filter(|p| p.is_ai_assistant)
        .cloned()
        .collect();

    // 3) Top by Memory (tie-break by CPU%)
    let mut by_mem = items;
    by_mem.sort_by(|a, b| {
        b.memory_bytes.cmp(&a.memory_bytes).then_with(|| {
            b.cpu_percent
                .partial_cmp(&a.cpu_percent)
                .unwrap_or(std::cmp::Ordering::Equal)
        })
    });
    let top_mem: Vec<ProcessUsageItem> = by_mem.into_iter().take(TOP_PROCESS_LIMIT).collect();

    AggregatedProcesses {
        total_processes: valid_count,
        ai_cpu_percent: round_one_decimal(ai_cpu_sum.clamp(0.0, 100.0)),
        ai_memory_bytes: ai_mem_sum,
        top_cpu,
        top_mem,
        ai_list,
    }
}

pub struct SystemMonitor {
    system: Option<System>,
    initialized: bool,
    self_pid: u32,
}

impl Default for SystemMonitor {
    fn default() -> Self {
        Self {
            system: System::new().ok(),
            initialized: false,
            self_pid: std::process::id(),
        }
    }
}

impl SystemMonitor {
    pub fn sample(&mut self) -> SystemResourceSnapshot {
        if self.system.is_none() {
            self.system = System::new().ok();
            self.initialized = false;
        }

        let Some(sys) = self.system.as_mut() else {
            return SystemResourceSnapshot {
                cpu_percent: 0.0,
                logical_cores: 1,
                memory_used_bytes: 0,
                memory_total_bytes: 0,
                memory_percent: 0.0,
                total_processes: 0,
                ai_cpu_percent: 0.0,
                ai_memory_bytes: 0,
                top_cpu_processes: Vec::new(),
                top_mem_processes: Vec::new(),
                ai_processes: Vec::new(),
                sampled_at: now_iso(),
            };
        };

        let proc_kind = ProcessRefreshKind::nothing()
            .with_cpu()
            .with_memory()
            .with_exe(UpdateKind::OnlyIfNotSet);

        if !self.initialized {
            sys.refresh_cpu_list(CpuRefreshKind::nothing());
            sys.refresh_cpu_usage();
            sys.refresh_processes_specifics(ProcessesToUpdate::All, true, proc_kind);
            std::thread::sleep(sysinfo::MINIMUM_CPU_UPDATE_INTERVAL);
            self.initialized = true;
        }

        sys.refresh_cpu_usage();
        sys.refresh_memory_specifics(MemoryRefreshKind::nothing().with_ram());
        sys.refresh_processes_specifics(ProcessesToUpdate::All, true, proc_kind);

        let logical_cores = (sys.cpus().len() as u32).max(1);
        let cpu_percent = round_one_decimal((sys.global_cpu_usage() as f64).clamp(0.0, 100.0));
        let memory_total_bytes = sys.total_memory();
        let memory_used_bytes = sys.used_memory().min(memory_total_bytes);
        let memory_percent = if memory_total_bytes > 0 {
            round_one_decimal(
                ((memory_used_bytes as f64 / memory_total_bytes as f64) * 100.0).clamp(0.0, 100.0),
            )
        } else {
            0.0
        };

        let raw_samples: Vec<RawProcessSample> = sys
            .processes()
            .iter()
            .map(|(pid, proc_)| RawProcessSample {
                pid: pid.as_u32(),
                name: proc_.name().to_string_lossy().to_string(),
                exe_path: proc_.exe().map(|p| p.to_string_lossy().to_string()),
                raw_cpu_percent: proc_.cpu_usage(),
                memory_bytes: proc_.memory(),
            })
            .collect();

        let agg = aggregate_process_samples(
            &raw_samples,
            logical_cores,
            memory_total_bytes,
            self.self_pid,
        );

        SystemResourceSnapshot {
            cpu_percent,
            logical_cores,
            memory_used_bytes,
            memory_total_bytes,
            memory_percent,
            total_processes: agg.total_processes,
            ai_cpu_percent: agg.ai_cpu_percent,
            ai_memory_bytes: agg.ai_memory_bytes,
            top_cpu_processes: agg.top_cpu,
            top_mem_processes: agg.top_mem,
            ai_processes: agg.ai_list,
            sampled_at: now_iso(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn groups_multiprocess_apps_normalizes_cpu_and_filters_idle() {
        let total_mem = 32 * 1024 * 1024 * 1024_u64; // 32 GiB
        let samples = vec![
            RawProcessSample {
                pid: 0,
                name: "System Idle Process".to_string(),
                exe_path: None,
                raw_cpu_percent: 1400.0,
                memory_bytes: 0,
            },
            RawProcessSample {
                pid: 101,
                name: "chrome.exe".to_string(),
                exe_path: None,
                raw_cpu_percent: 80.0, // 80 / 16 = 5.0%
                memory_bytes: 1_500_000_000,
            },
            RawProcessSample {
                pid: 102,
                name: "chrome.exe".to_string(),
                exe_path: None,
                raw_cpu_percent: 48.0, // 48 / 16 = 3.0% -> total 8.0%
                memory_bytes: 900_000_000,
            },
            RawProcessSample {
                pid: 205,
                name: "claude.exe".to_string(),
                exe_path: Some("C:\\Users\\demo\\.local\\bin\\claude.exe".to_string()),
                raw_cpu_percent: 192.0, // 192 / 16 = 12.0%
                memory_bytes: 620_000_000,
            },
            RawProcessSample {
                pid: 310,
                name: "language_server_windows_x64.exe".to_string(),
                exe_path: Some(
                    "C:\\Users\\demo\\AppData\\Local\\Programs\\Antigravity\\language_server_windows_x64.exe"
                        .to_string(),
                ),
                raw_cpu_percent: 32.0, // 2.0%
                memory_bytes: 840_000_000,
            },
            RawProcessSample {
                pid: 999,
                name: "ai-usage-popup.exe".to_string(),
                exe_path: None,
                raw_cpu_percent: 1.6, // 0.1%
                memory_bytes: 42_000_000,
            },
        ];

        let agg = aggregate_process_samples(&samples, 16, total_mem, 999);
        assert_eq!(agg.total_processes, 5);
        assert_eq!(agg.top_cpu[0].display_name, "Claude Code");
        assert_eq!(agg.top_cpu[0].cpu_percent, 12.0);
        assert!(agg.top_cpu[0].is_ai_assistant);

        assert_eq!(agg.top_cpu[1].display_name, "Chrome");
        assert_eq!(agg.top_cpu[1].process_count, 2);
        assert_eq!(agg.top_cpu[1].cpu_percent, 8.0);
        assert_eq!(agg.top_cpu[1].memory_bytes, 2_400_000_000);

        assert_eq!(agg.top_mem[0].display_name, "Chrome");
        assert_eq!(agg.ai_list.len(), 3); // Claude Code, Antigravity 엔진, 강인T 조교실
        assert_eq!(agg.ai_cpu_percent, 14.1);
        assert!(agg
            .ai_list
            .iter()
            .any(|p| p.is_self && p.display_name == "강인T 조교실"));
    }

    #[test]
    fn live_system_monitor_samples_real_host_metrics() {
        let mut monitor = SystemMonitor::default();
        let snap = monitor.sample();
        assert!(snap.logical_cores >= 1);
        assert!(snap.memory_total_bytes > 0);
        assert!(snap.total_processes > 0);
        assert!(!snap.top_mem_processes.is_empty());
    }
}
