//! Benchmark: render the sample templates 3 times, report timings.
//!
//! Runs in-process (no subprocess spawn): render PNG at 800x600 and
//! SVG for the `regions` template, plus a PNG render of `cities`.
//! Peak RSS is read from /proc/self/status VmHWM (Linux only; 0
//! elsewhere).

use std::time::Instant;

use crate::geojson::parse;
use crate::proj::Projection;
use crate::render::{render_png, render_svg};
use crate::style::Style;
use crate::templates;

fn peak_rss_kib() -> u64 {
    #[cfg(target_os = "linux")]
    {
        if let Ok(s) = std::fs::read_to_string("/proc/self/status") {
            for line in s.lines() {
                if let Some(v) = line.strip_prefix("VmHWM:") {
                    let num: String = v.chars().filter(|c| c.is_ascii_digit()).collect();
                    return num.parse().unwrap_or(0);
                }
            }
        }
        0
    }
    #[cfg(not(target_os = "linux"))]
    {
        0
    }
}

/// Run the benchmark and print a machine-friendly report.
/// Returns the (render_ms_mean, rss_kib) pair for the caller.
pub fn run_bench() -> (f64, u64) {
    let style = Style::default();
    let regions = parse(templates::template("regions").unwrap()).unwrap();
    let cities = parse(templates::template("cities").unwrap()).unwrap();
    let mut times = [0.0f64; 3];
    for (i, t) in times.iter_mut().enumerate() {
        let start = Instant::now();
        let _ = render_png(&regions, Projection::Mercator, &style, 800, 600);
        let _ = render_png(&cities, Projection::Mercator, &style, 800, 600);
        let _ = render_svg(&regions, Projection::Mercator, &style, 800, 600);
        *t = start.elapsed().as_secs_f64() * 1000.0;
        let _ = i;
    }
    times.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let mean = times.iter().sum::<f64>() / 3.0;
    let rss = peak_rss_kib();
    println!(
        "render (regions + cities PNG 800x600 + regions SVG, 3 runs): {:.1} ms mean ({:.1} / {:.1} / {:.1})",
        mean, times[0], times[1], times[2]
    );
    println!("peak RSS: {rss} KiB");
    (mean, rss)
}
