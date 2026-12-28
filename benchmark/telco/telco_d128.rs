// SPDX-FileCopyrightText: 2026 MiguelDecimal128
// SPDX-License-Identifier: MIT
use std::env;
use std::fs::File;
use std::io::{self, BufReader, BufWriter, Read, Write};
use std::path::Path;
use std::time::Instant;

use decimal128::{Decimal128, DecimalContext, Rounding};

fn main() -> io::Result<()> {
    let mut sum_t = Decimal128::parse("0").unwrap();
    let mut sum_b = Decimal128::parse("0").unwrap();
    let mut sum_d = Decimal128::parse("0").unwrap();

    let baserate = Decimal128::parse("0.0013").unwrap();
    let distrate = Decimal128::parse("0.00894").unwrap();
    let basetax = Decimal128::parse("0.0675").unwrap();
    let disttax = Decimal128::parse("0.0341").unwrap();
    let quantum_hundredth = Decimal128::parse("0.01").unwrap();

    let ctx_half_even = DecimalContext::with_rounding(Rounding::TiesToEven);
    let ctx_toward_zero = DecimalContext::with_rounding(Rounding::TowardZero);

    // Default input: the 1e6 primary workload from the decimal128-resources
    // submodule, resolved from the crate root (cwd-independent). Override with a
    // path argument.
    let mut filein = format!(
        "{}/resources/telco/expon180.1e6b",
        env!("CARGO_MANIFEST_DIR")
    );
    let mut fileou = std::env::temp_dir()
        .join("benchmark/telco/out/rust/telco.out")
        .to_string_lossy()
        .into_owned();
    let mut calc = true;
    let mut tax = true;

    let args: Vec<String> = env::args().collect();
    let mut j = 0;
    for i in 1..args.len() {
        if args[i].starts_with('-') {
            match args[i].as_str() {
                "-nocalc" => calc = false,
                "-notax" => tax = false,
                flag => println!("Flag '{}' ignored", flag),
            }
        } else {
            j += 1;
            if j == 1 {
                filein = args[i].clone();
            } else if j == 2 {
                fileou = args[i].clone();
            } else {
                println!("Extra parameter '{}' ignored", args[i]);
            }
        }
    }

    println!("telco decimal128-rust benchmark; processing '{}'", filein);

    if Path::new(&fileou).exists() {
        let _ = std::fs::remove_file(&fileou);
    }

    let inp_file = File::open(&filein)?;
    let mut reader = BufReader::new(inp_file);

    if let Some(parent) = Path::new(&fileou).parent() {
        std::fs::create_dir_all(parent)?;
    }
    let oup_file = File::create(&fileou)?;
    let mut writer = BufWriter::new(oup_file);

    let t_start = Instant::now();
    let mut numbers = 0;
    let mut buffer = [0u8; 8];

    while reader.read_exact(&mut buffer).is_ok() {
        numbers += 1;
        let out_str = if calc {
            let duration = u64::from_be_bytes(buffer);
            let calltype = duration & 0x01;

            let n = Decimal128::from_u128_exactly(duration as u128).unwrap();
            let rate = if calltype == 0 { baserate } else { distrate };
            let p = rate * n;

            // Round price to 2 decimal places using round-half-even
            let p = ctx_half_even.quantized_to(p, quantum_hundredth);

            let mut t = p;
            if tax {
                // Truncate basic tax to 2 decimal places (round toward zero)
                let b = p * basetax;
                let b = ctx_toward_zero.quantized_to(b, quantum_hundredth);
                sum_b += b;
                t += b;

                if calltype != 0 {
                    // Truncate distance tax to 2 decimal places (round toward zero)
                    let d = p * disttax;
                    let d = ctx_toward_zero.quantized_to(d, quantum_hundredth);
                    sum_d += d;
                    t += d;
                }
            }
            sum_t += t;
            t.to_string()
        } else {
            String::from("0.77")
        };

        write!(writer, "{}\r\n", out_str)?;
    }

    writer.flush()?;
    let t_finis = t_start.elapsed();
    let total_us = t_finis.as_micros() as f64;

    println!("-- telco Rust benchmark result --");
    println!("   {} numbers read from '{}'", numbers, filein);
    println!(
        "   Time per number: {:7.3}us [{}]",
        total_us / numbers as f64,
        numbers
    );
    println!("--");
    println!("   sumT = {}", sum_t);
    println!("   sumB = {}", sum_b);
    println!("   sumD = {}", sum_d);

    Ok(())
}
