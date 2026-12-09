use image::{codecs::tiff::TiffDecoder, ImageDecoder, ImageFormat};
use std::{fs, hint::black_box, io::Cursor, path::Path, time::Instant};

fn decode(input: &[u8], mode: &str, output: &mut Vec<u8>) -> Result<(u32, u32), String> {
    if mode == "direct" {
        let decoder = TiffDecoder::new(Cursor::new(input)).map_err(|error| error.to_string())?;
        let dimensions = decoder.dimensions();
        let bytes = usize::try_from(decoder.total_bytes())
            .map_err(|_| "output too large".to_string())?;
        output.resize(bytes, 0);
        decoder
            .read_image(output)
            .map_err(|error| error.to_string())?;
        return Ok(dimensions);
    }

    // The high-level image APIs own their output. Drop the preceding allocation
    // so allocator reuse in this harness does not turn them into in-place APIs.
    drop(std::mem::take(output));
    let decoded = image::load_from_memory_with_format(input, ImageFormat::Tiff)
        .map_err(|error| error.to_string())?;
    let dimensions = (decoded.width(), decoded.height());
    *output = if mode == "rgba" {
        decoded.into_rgba8().into_raw()
    } else {
        decoded.into_bytes()
    };
    Ok(dimensions)
}

fn hash(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf29ce484222325u64, |value, byte| {
        (value ^ u64::from(*byte)).wrapping_mul(0x100000001b3)
    })
}

fn peak_rss_kib() -> i64 {
    fs::read_to_string("/proc/self/status")
        .ok()
        .and_then(|text| {
            text.lines().find_map(|line| {
                line.strip_prefix("VmHWM:")
                    .and_then(|tail| tail.split_whitespace().next())
                    .and_then(|value| value.parse().ok())
            })
        })
        .unwrap_or(-1)
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.get(1).is_some_and(|arg| arg == "--version") {
        println!("image 0.25.10 / public TIFF decoder");
        return;
    }
    assert!(
        (4..=5).contains(&args.len()),
        "INPUT MODE MILLISECONDS [DUMP]"
    );
    let input = fs::read(&args[1]).expect("read input");
    let mode = args[2].as_str();
    assert!(
        matches!(mode, "rgba" | "native" | "direct"),
        "MODE must be rgba, native or direct"
    );
    let milliseconds: f64 = args[3].parse().expect("milliseconds");
    let mut output = Vec::new();
    let (width, height) = decode(&input, mode, &mut output).unwrap_or_else(|error| {
        eprintln!("decode error: {error}");
        std::process::exit(2);
    });
    let output_len = output.len();

    let one_start = Instant::now();
    assert_eq!(
        decode(&input, mode, &mut output).expect("repeat decode"),
        (width, height)
    );
    let one = one_start.elapsed().as_secs_f64().max(1e-9);
    let mut elapsed = one;
    let mut iterations = 1u64;
    if milliseconds > 0.0 {
        let target = milliseconds / 1000.0;
        let batch = ((target / one) as u64 + 1).min(100_000);
        let start = Instant::now();
        iterations = 0;
        loop {
            for _ in 0..batch {
                assert_eq!(
                    decode(black_box(&input), mode, &mut output).expect("timed decode"),
                    (width, height)
                );
                black_box(&output);
            }
            iterations += batch;
            elapsed = start.elapsed().as_secs_f64();
            if elapsed >= target {
                break;
            }
        }
    }
    if let Some(path) = args.get(4) {
        fs::write(Path::new(path), &output).expect("write output");
    }
    assert_eq!(output_len, output.len());
    println!(
        "{{\"width\":{width},\"height\":{height},\"bytes\":{},\"iterations\":{iterations},\"seconds\":{elapsed:.9},\"ns_per_operation\":{:.9},\"peak_rss_kib\":{},\"hash\":\"{:016x}\"}}",
        output.len(),
        elapsed * 1e9 / iterations as f64,
        peak_rss_kib(),
        hash(&output)
    );
}
