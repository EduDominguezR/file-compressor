mod common;

use common::*;
use megacompress::engine::cancel::CancelFlag;
use megacompress::engine::limits::Limits;
use megacompress::engine::mode::Mode;
use megacompress::engine::orchestrator::{analyze, run, run_quiet, Job};
use megacompress::engine::Msg;
use megacompress::error::Error;
use std::time::{Duration, Instant};
use zip::CompressionMethod;

fn measure(mode: Mode) {
    let d = tempfile::tempdir().unwrap();
    let z = d.path().join("mixed.zip");
    let mut entries = Vec::new();
    for i in 0..8 {
        entries.push((
            format!("documents/{i}.csv"),
            text(20_000, &format!("record-{i}")),
        ));
        entries.push((format!("media/{i}.jpg"), noise(1024 * 1024, i)));
    }
    make_zip(&z, &entries, CompressionMethod::Stored, false);
    let original = file_bytes(&z);
    let start = Instant::now();
    let analysis = analyze(&z, d.path(), &Limits::default()).unwrap();
    let analysis_seconds = start.elapsed().as_secs_f64();
    let mut job = Job::new(z.clone(), mode);
    job.analysis = Some(analysis.clone());
    let report = run_quiet(&job, &CancelFlag::new()).unwrap();
    assert_eq!(file_bytes(&z), original);
    assert_eq!(extract(&report.path, mode), expected_map(&entries));
    assert_eq!(listing(d.path()).len(), 2);
    println!(
        "MEASURE mode={mode:?} zip={} uncompressed={} analysis_s={analysis_seconds:.6} operation_s={:.6} output={} estimate={:?}",
        original.len(), analysis.info.total_bytes, report.elapsed.as_secs_f64(),
        report.output_size, analysis.estimate(mode)
    );
}

#[test]
#[ignore = "medición explícita release, fixture sintético menor de 50 MiB"]
fn measure_fast() {
    measure(Mode::Fast);
}

#[test]
#[ignore = "medición explícita release, fixture sintético menor de 50 MiB"]
fn measure_max() {
    measure(Mode::Max);
}

fn cancellation(mode: Mode) {
    let d = tempfile::tempdir().unwrap();
    let z = d.path().join("cancel.zip");
    let entries: Vec<_> = (0..4)
        .map(|i| (format!("{i}.bin"), noise(3 * 1024 * 1024, i)))
        .collect();
    make_zip(&z, &entries, CompressionMethod::Stored, false);
    let original = file_bytes(&z);
    let job = Job::new(z.clone(), mode);
    let cancel = CancelFlag::new();
    let flag = cancel.clone();
    let (tx, rx) = crossbeam_channel::unbounded();
    let worker = std::thread::spawn(move || run(&job, &flag, tx, None));
    loop {
        let event = rx
            .recv_timeout(Duration::from_secs(60))
            .expect("sin progreso");
        if let Msg::Progress(s) = event {
            let ready = match mode {
                Mode::Fast => s.done > 0,
                Mode::Max => s.status.contains("último bloque"),
            };
            if ready {
                break;
            }
        }
    }
    // Permite que el codificador entre en el bloque pendiente antes de pedir cancelación.
    if mode == Mode::Max {
        std::thread::sleep(Duration::from_millis(20));
    }
    let requested = Instant::now();
    cancel.cancel();
    let result = worker.join().unwrap();
    let latency = requested.elapsed();
    assert!(matches!(result, Err(Error::Cancelled)), "{result:?}");
    assert_eq!(file_bytes(&z), original);
    assert_eq!(listing(d.path()), vec!["cancel.zip"]);
    println!(
        "CANCEL mode={mode:?} latency_s={:.6}",
        latency.as_secs_f64()
    );
}

#[test]
fn cancellation_fast() {
    cancellation(Mode::Fast);
}

#[test]
fn cancellation_max_buffered() {
    cancellation(Mode::Max);
}
