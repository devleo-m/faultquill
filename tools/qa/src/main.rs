use clap::{Args, Parser, Subcommand};
use std::{
    collections::{HashMap, HashSet},
    env, fs,
    path::Path,
    thread,
    time::{Duration, Instant},
};

#[derive(Parser)]
#[command(name = "fq-qa", about = "FaultQuill QA measurement tools")]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Sample Linux process-tree RSS and CPU. No elevated privileges required.
    MeasureIdle(MeasureIdleArgs),
    /// Summarize manually measured release-build timings from a CSV file.
    SummarizeLatency(SummarizeLatencyArgs),
}

#[derive(Args)]
struct MeasureIdleArgs {
    /// PID of the installed release FaultQuill process, not pnpm or cargo
    pid: u32,
    /// Sampling duration in seconds (5–600)
    #[arg(long, default_value_t = 30)]
    seconds: u64,
    /// Sampling interval in seconds (0.25–10)
    #[arg(long, default_value_t = 1.0)]
    interval: f64,
}

#[derive(Args)]
struct SummarizeLatencyArgs {
    /// CSV file with header capture_to_form_ms,save_to_report_ms and at least 20 rows
    csv_file: String,
}

// Fields extracted from /proc/{pid}/stat after the comm field.
struct StatEntry {
    ppid: u32,
    starttime: u64,
    cpu_ticks: u64,
    rss_pages: u64,
}

fn read_proc_table() -> HashMap<u32, StatEntry> {
    let mut table = HashMap::new();
    let Ok(dir) = fs::read_dir("/proc") else {
        return table;
    };
    for entry in dir.flatten() {
        let name = entry.file_name();
        let s = name.to_string_lossy();
        let Ok(pid) = s.parse::<u32>() else {
            continue;
        };
        let raw = match fs::read_to_string(Path::new("/proc").join(&*s).join("stat")) {
            Ok(r) => r,
            Err(_) => continue,
        };
        // comm may contain spaces and parens; find the last ')' to split safely.
        let Some(close) = raw.rfind(')') else {
            continue;
        };
        let rest: Vec<&str> = raw[close + 2..].split_ascii_whitespace().collect();
        if rest.len() < 22 {
            continue;
        }
        let (Ok(ppid), Ok(utime), Ok(stime), Ok(starttime), Ok(rss)) = (
            rest[1].parse::<u32>(),
            rest[11].parse::<u64>(),
            rest[12].parse::<u64>(),
            rest[19].parse::<u64>(),
            rest[21].parse::<u64>(),
        ) else {
            continue;
        };
        table.insert(
            pid,
            StatEntry {
                ppid,
                starttime,
                cpu_ticks: utime + stime,
                rss_pages: rss,
            },
        );
    }
    table
}

fn process_tree(root: u32, table: &HashMap<u32, StatEntry>) -> HashSet<u32> {
    let mut ids: HashSet<u32> = [root].into();
    loop {
        let more: HashSet<u32> = table
            .iter()
            .filter(|(pid, e)| ids.contains(&e.ppid) && !ids.contains(*pid))
            .map(|(pid, _)| *pid)
            .collect();
        if more.is_empty() {
            break;
        }
        ids.extend(more);
    }
    ids.retain(|pid| table.contains_key(pid));
    ids
}

fn set_stable(
    cur: &HashSet<u32>,
    prev: &HashSet<u32>,
    cur_table: &HashMap<u32, StatEntry>,
    prev_table: &HashMap<u32, StatEntry>,
) -> bool {
    cur == prev
        && cur.iter().all(|pid| {
            cur_table.get(pid).map(|e| e.starttime) == prev_table.get(pid).map(|e| e.starttime)
        })
}

fn round3(v: f64) -> f64 {
    (v * 1000.0).round() / 1000.0
}

fn run_measure_idle(args: MeasureIdleArgs) -> Result<(), String> {
    if !args.interval.is_finite() || !(0.25..=10.0).contains(&args.interval) {
        return Err("--interval must be between 0.25 and 10 seconds".into());
    }
    if !(5..=600).contains(&args.seconds) {
        return Err("--seconds must be between 5 and 600".into());
    }

    let ticks = unsafe { libc::sysconf(libc::_SC_CLK_TCK) } as f64;
    let page = unsafe { libc::sysconf(libc::_SC_PAGE_SIZE) } as f64;
    let display_server = env::var("XDG_SESSION_TYPE").unwrap_or_else(|_| "unknown".into());

    let mut prev_table = read_proc_table();
    let mut prev_tree = process_tree(args.pid, &prev_table);
    if !prev_tree.contains(&args.pid) {
        return Err(format!("PID {} not found in /proc", args.pid));
    }
    let identity = prev_table[&args.pid].starttime;

    let interval = Duration::from_secs_f64(args.interval);
    let deadline = Instant::now() + Duration::from_secs(args.seconds);
    let mut samples: Vec<serde_json::Value> = Vec::new();
    let mut before = Instant::now();

    while Instant::now() < deadline {
        let sleep = interval.min(deadline.saturating_duration_since(Instant::now()));
        thread::sleep(sleep);

        let cur_table = read_proc_table();
        let now = Instant::now();

        if cur_table.get(&args.pid).map(|e| e.starttime) != Some(identity) {
            return Err("root process ended or PID was reused; sample invalid".into());
        }

        let cur_tree = process_tree(args.pid, &cur_table);
        let elapsed = now.duration_since(before).as_secs_f64();

        let cpu_delta: u64 = cur_tree
            .iter()
            .filter(|pid| prev_tree.contains(pid))
            .filter(|pid| cur_table[*pid].starttime == prev_table[*pid].starttime)
            .map(|pid| {
                cur_table[pid]
                    .cpu_ticks
                    .saturating_sub(prev_table[pid].cpu_ticks)
            })
            .sum();

        let rss_sum: u64 = cur_tree.iter().map(|pid| cur_table[pid].rss_pages).sum();
        let stable = set_stable(&cur_tree, &prev_tree, &cur_table, &prev_table);

        samples.push(serde_json::json!({
            "cpu_pct_one_core": round3(cpu_delta as f64 / ticks / elapsed * 100.0),
            "rss_mib_sum": round3(rss_sum as f64 * page / 1_048_576.0),
            "processes": cur_tree.len(),
            "stable_process_set": stable,
        }));

        prev_table = cur_table;
        prev_tree = cur_tree;
        before = now;
    }

    if samples.is_empty() {
        return Err("no samples collected".into());
    }

    let cpu_values: Vec<f64> = samples
        .iter()
        .map(|s| s["cpu_pct_one_core"].as_f64().unwrap())
        .collect();
    let rss_values: Vec<f64> = samples
        .iter()
        .map(|s| s["rss_mib_sum"].as_f64().unwrap())
        .collect();

    let mean_cpu = round3(cpu_values.iter().sum::<f64>() / cpu_values.len() as f64);
    let median_rss = round3(median(&rss_values));
    let max_rss = rss_values.iter().cloned().fold(f64::NEG_INFINITY, f64::max);
    let all_stable = samples
        .iter()
        .all(|s| s["stable_process_set"].as_bool().unwrap_or(false));

    let out = serde_json::json!({
        "display_server": display_server,
        "duration_seconds_requested": args.seconds,
        "samples": samples,
        "mean_cpu_pct_one_core": mean_cpu,
        "median_rss_mib_sum": median_rss,
        "max_rss_mib_sum": max_rss,
        "all_process_sets_stable": all_stable,
        "limits": "RSS sum can double-count shared pages; CPU omits short-lived children and unrelated Flameshot daemons. Repeat unstable idle samples.",
    });
    println!("{}", serde_json::to_string_pretty(&out).unwrap());
    Ok(())
}

fn median(sorted_or_not: &[f64]) -> f64 {
    let mut v = sorted_or_not.to_vec();
    v.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let n = v.len();
    if n % 2 == 1 {
        v[n / 2]
    } else {
        (v[n / 2 - 1] + v[n / 2]) / 2.0
    }
}

fn p95_nearest_rank(sorted: &[f64]) -> f64 {
    let n = sorted.len();
    // ceil(0.95 * n) - 1, 0-indexed
    let idx = ((0.95 * n as f64).ceil() as usize)
        .saturating_sub(1)
        .min(n - 1);
    sorted[idx]
}

fn run_summarize_latency(args: SummarizeLatencyArgs) -> Result<(), String> {
    let content = fs::read_to_string(&args.csv_file)
        .map_err(|e| format!("cannot read {}: {e}", args.csv_file))?;

    let mut lines = content.lines();
    let header = lines.next().ok_or("CSV is empty")?;
    let cols: Vec<&str> = header.split(',').map(str::trim).collect();
    let col_capture = cols
        .iter()
        .position(|&c| c == "capture_to_form_ms")
        .ok_or("missing column capture_to_form_ms")?;
    let col_save = cols
        .iter()
        .position(|&c| c == "save_to_report_ms")
        .ok_or("missing column save_to_report_ms")?;

    let mut capture_vals: Vec<f64> = Vec::new();
    let mut save_vals: Vec<f64> = Vec::new();

    for (i, line) in lines.enumerate() {
        if line.trim().is_empty() {
            continue;
        }
        let fields: Vec<&str> = line.split(',').collect();
        let parse = |idx: usize| -> Result<f64, String> {
            let raw = fields.get(idx).copied().unwrap_or("").trim();
            let v: f64 = raw
                .parse()
                .map_err(|_| format!("invalid value at row {}, col {idx}: {raw:?}", i + 2))?;
            if !v.is_finite() || v < 0.0 {
                return Err(format!(
                    "negative or non-finite value at row {}, col {idx}",
                    i + 2
                ));
            }
            Ok(v)
        };
        capture_vals.push(parse(col_capture)?);
        save_vals.push(parse(col_save)?);
    }

    if capture_vals.len() < 20 {
        return Err(format!(
            "need at least 20 successful trials, got {}; record failures separately",
            capture_vals.len()
        ));
    }

    let summarize = |vals: &[f64]| -> serde_json::Value {
        let mut sorted = vals.to_vec();
        sorted.sort_by(|a, b| a.partial_cmp(b).unwrap());
        serde_json::json!({
            "median": median(&sorted),
            "p95": p95_nearest_rank(&sorted),
            "max": sorted.last().copied().unwrap_or(0.0),
        })
    };

    let out = serde_json::json!({
        "trials": capture_vals.len(),
        "p95_method": "nearest rank",
        "capture_to_form_ms": summarize(&capture_vals),
        "save_to_report_ms": summarize(&save_vals),
    });
    println!("{}", serde_json::to_string_pretty(&out).unwrap());
    Ok(())
}

fn main() {
    let cli = Cli::parse();
    let result = match cli.command {
        Command::MeasureIdle(args) => run_measure_idle(args),
        Command::SummarizeLatency(args) => run_summarize_latency(args),
    };
    if let Err(e) = result {
        eprintln!("fq-qa: {e}");
        std::process::exit(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn median_odd_and_even() {
        assert_eq!(median(&[1.0, 2.0, 3.0]), 2.0);
        assert_eq!(median(&[1.0, 2.0, 3.0, 4.0]), 2.5);
    }

    #[test]
    fn p95_nearest_rank_matches_python() {
        // 20 values: ceil(0.95 * 20) - 1 = 19 - 1 = 18 (0-indexed)
        let vals: Vec<f64> = (1..=20).map(|x| x as f64).collect();
        let mut sorted = vals.clone();
        sorted.sort_by(|a, b| a.partial_cmp(b).unwrap());
        assert_eq!(p95_nearest_rank(&sorted), 19.0);
    }

    #[test]
    fn summarize_latency_rejects_fewer_than_20_rows() {
        let dir = tempdir();
        let path = dir.join("lat.csv");
        let mut content = "capture_to_form_ms,save_to_report_ms\n".to_string();
        for i in 0..19 {
            content.push_str(&format!("{},{}\n", i * 10, i * 10));
        }
        fs::write(&path, content).unwrap();
        let result = run_summarize_latency(SummarizeLatencyArgs {
            csv_file: path.to_string_lossy().into(),
        });
        assert!(result.is_err());
        assert!(result.unwrap_err().contains("20"));
    }

    #[test]
    fn summarize_latency_accepts_20_rows_and_produces_valid_json() {
        let dir = tempdir();
        let path = dir.join("lat.csv");
        let mut content = "capture_to_form_ms,save_to_report_ms\n".to_string();
        for i in 1..=20 {
            content.push_str(&format!("{},{}\n", i * 10, i * 5));
        }
        fs::write(&path, content).unwrap();
        run_summarize_latency(SummarizeLatencyArgs {
            csv_file: path.to_string_lossy().into(),
        })
        .unwrap();
    }

    fn tempdir() -> std::path::PathBuf {
        let p = std::env::temp_dir().join(format!(
            "fq-qa-test-{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .subsec_nanos()
        ));
        fs::create_dir_all(&p).unwrap();
        p
    }
}
