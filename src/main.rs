use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

const IMAGE_EXTS: &[&str] = &[
    "jpg", "jpeg", "jfif", "png", "gif", "bmp", "tif", "tiff", "webp", "heic", "heif", "avif",
    "svg", "ico", "raw", "cr2", "cr3", "nef", "arw", "dng", "orf", "rw2", "raf", "pef",
];

struct Args {
    root: PathBuf,
    min_images: usize,
    min_ratio: f64,
    top: Option<usize>,
    follow_hidden: bool,
}

struct Folder {
    path: PathBuf,
    images: usize,
    others: usize,
}

impl Folder {
    fn ratio(&self) -> f64 {
        let total = self.images + self.others;
        if total == 0 { 0.0 } else { self.images as f64 / total as f64 }
    }
}

fn is_image(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .map(|e| {
            let lower = e.to_ascii_lowercase();
            IMAGE_EXTS.iter().any(|ext| *ext == lower)
        })
        .unwrap_or(false)
}

fn is_hidden(path: &Path) -> bool {
    path.file_name()
        .and_then(|n| n.to_str())
        .map(|n| n.starts_with('.'))
        .unwrap_or(false)
}

fn scan(dir: &Path, args: &Args, out: &mut Vec<Folder>) {
    let entries = match fs::read_dir(dir) {
        Ok(e) => e,
        Err(e) => {
            eprintln!("warn: cannot read {}: {}", dir.display(), e);
            return;
        }
    };

    let mut images = 0usize;
    let mut others = 0usize;
    let mut subdirs = Vec::new();

    for entry in entries.flatten() {
        let path = entry.path();
        if !args.follow_hidden && is_hidden(&path) {
            continue;
        }
        let file_type = match entry.file_type() {
            Ok(ft) => ft,
            Err(_) => continue,
        };
        if file_type.is_dir() {
            subdirs.push(path);
        } else if file_type.is_file() {
            if is_image(&path) {
                images += 1;
            } else {
                others += 1;
            }
        }
    }

    if images + others > 0 {
        out.push(Folder { path: dir.to_path_buf(), images, others });
    }

    for sub in subdirs {
        scan(&sub, args, out);
    }
}

fn parse_args() -> Result<Args, String> {
    let mut iter = env::args().skip(1);
    let mut root: Option<PathBuf> = None;
    let mut min_images = 5usize;
    let mut min_ratio = 0.7f64;
    let mut top: Option<usize> = None;
    let mut follow_hidden = false;

    while let Some(arg) = iter.next() {
        match arg.as_str() {
            "-h" | "--help" => {
                print_help();
                std::process::exit(0);
            }
            "--min-images" => {
                let v = iter.next().ok_or("--min-images requires a value")?;
                min_images = v.parse().map_err(|_| format!("invalid --min-images: {}", v))?;
            }
            "--min-ratio" => {
                let v = iter.next().ok_or("--min-ratio requires a value")?;
                min_ratio = v.parse().map_err(|_| format!("invalid --min-ratio: {}", v))?;
                if !(0.0..=1.0).contains(&min_ratio) {
                    return Err("--min-ratio must be between 0 and 1".into());
                }
            }
            "--top" => {
                let v = iter.next().ok_or("--top requires a value")?;
                top = Some(v.parse().map_err(|_| format!("invalid --top: {}", v))?);
            }
            "--hidden" => follow_hidden = true,
            other if other.starts_with("--") => return Err(format!("unknown flag: {}", other)),
            _ => {
                if root.is_some() {
                    return Err("multiple directories given".into());
                }
                root = Some(PathBuf::from(arg));
            }
        }
    }

    Ok(Args {
        root: root.ok_or("missing directory argument")?,
        min_images,
        min_ratio,
        top,
        follow_hidden,
    })
}

fn print_help() {
    println!(
        "picfinder — find folders that contain mostly pictures

Usage:
    picfinder <DIR> [options]

Options:
    --min-images N    minimum image count to report (default: 5)
    --min-ratio  R    minimum images/total ratio, 0..1 (default: 0.7)
    --top        N    show only the top N matches
    --hidden          include hidden files and folders (those starting with '.')
    -h, --help        show this help"
    );
}

fn main() -> ExitCode {
    let args = match parse_args() {
        Ok(a) => a,
        Err(e) => {
            eprintln!("error: {}\n", e);
            print_help();
            return ExitCode::from(2);
        }
    };

    if !args.root.is_dir() {
        eprintln!("error: not a directory: {}", args.root.display());
        return ExitCode::from(1);
    }

    let mut folders = Vec::new();
    scan(&args.root, &args, &mut folders);

    folders.retain(|f| f.images >= args.min_images && f.ratio() >= args.min_ratio);
    folders.sort_by(|a, b| {
        b.images.cmp(&a.images).then_with(|| {
            b.ratio()
                .partial_cmp(&a.ratio())
                .unwrap_or(std::cmp::Ordering::Equal)
        })
    });

    if let Some(n) = args.top {
        folders.truncate(n);
    }

    if folders.is_empty() {
        println!("No folders matched (try lowering --min-images or --min-ratio).");
        return ExitCode::SUCCESS;
    }

    println!("{:>6}  {:>7}  {:>7}  {}", "RATIO", "IMAGES", "OTHERS", "PATH");
    for f in &folders {
        println!(
            "{:>5.0}%  {:>7}  {:>7}  {}",
            f.ratio() * 100.0,
            f.images,
            f.others,
            f.path.display()
        );
    }

    ExitCode::SUCCESS
}
