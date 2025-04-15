use criterion::{BenchmarkId, Criterion, black_box, criterion_group, criterion_main};
use dumpml::{FsScanner, FsScannerOpts};
use std::{fs, io, path::PathBuf};

fn setup_repo(name: &str, url: &str, use_shallow: bool) -> io::Result<PathBuf> {
    let cache_dir = dirs::cache_dir()
        .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "Cache directory not found"))?
        .join("scanner-bench-fixtures");
    fs::create_dir_all(&cache_dir)?;

    let repo_dir = cache_dir.join(name);

    if !repo_dir.exists() {
        println!("Cloning {} for benchmarking (one-time setup)...", name);
        let mut cmd = std::process::Command::new("git");
        cmd.arg("clone");
        if use_shallow {
            cmd.arg("--depth=1");
        }
        let output = cmd.arg(url).arg(&repo_dir).output()?;

        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            let stdout = String::from_utf8_lossy(&output.stdout);
            eprintln!("Git clone stdout:\n{}", stdout);
            eprintln!("Git clone stderr:\n{}", stderr);
            return Err(io::Error::new(
                io::ErrorKind::Other,
                format!(
                    "Failed to clone {} (exit code: {:?})",
                    name,
                    output.status.code()
                ),
            ));
        }
        println!("Cloning complete.");
    } else if !repo_dir.is_dir() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            format!(
                "Fixture path {} exists but is not a directory.",
                repo_dir.display()
            ),
        ));
    } else {
        println!("Using existing {} clone at {}", name, repo_dir.display());
    }

    Ok(repo_dir)
}

fn get_scanner_configs() -> Vec<(&'static str, FsScannerOpts)> {
    vec![
        ("Default", FsScannerOpts::default()),
        (
            "NoContent",
            FsScannerOpts {
                read_content: false,
                ..Default::default()
            },
        ),
        (
            "NoGitignore",
            FsScannerOpts {
                respect_gitignore: false,
                respect_git_global: false,
                respect_git_exclude: false,
                ..Default::default()
            },
        ),
        (
            "LargeFileSkip",
            FsScannerOpts {
                max_file_size_for_content: Some(100 * 1024),
                ..Default::default()
            },
        ),
    ]
}

fn bench_repo(c: &mut Criterion, name: &str, repo_path: PathBuf) {
    println!("Starting benchmarks on: {}", repo_path.display());

    let mut group = c.benchmark_group(format!("{} Scan", name));

    for (config_name, opts) in get_scanner_configs() {
        let bench_id = BenchmarkId::new("Scan", config_name);

        group.bench_with_input(bench_id, &opts, |b, current_opts| {
            b.iter(|| {
                let scanner = FsScanner::new(
                    black_box(&repo_path),
                    black_box(current_opts.to_owned()),
                    None,
                )
                .unwrap();

                black_box(
                    scanner
                        .scan()
                        .expect("Scan failed during benchmark iteration"),
                );
            });
        });
    }

    group.finish();
}

fn bench_on_ml_stable_diffusion(c: &mut Criterion) {
    let repo_path = setup_repo(
        "ml-stable-diffusion",
        "https://github.com/apple/ml-stable-diffusion.git",
        false,
    )
    .expect("Failed to setup ml-stable-diffusion git fixture for benchmarking");

    bench_repo(c, "ml-stable-diffusion", repo_path);
}

fn bench_on_gecko_dev(c: &mut Criterion) {
    let repo_path = setup_repo(
        "gecko-dev",
        "https://github.com/mozilla/gecko-dev.git",
        true,
    )
    .expect("Failed to setup gecko-dev git fixture for benchmarking");

    bench_repo(c, "gecko-dev", repo_path);
}

criterion_group!(
    name = benches;
    config = Criterion::default().sample_size(10);
    targets = bench_on_ml_stable_diffusion, bench_on_gecko_dev
);

criterion_main!(benches);
