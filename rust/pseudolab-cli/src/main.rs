//! CLI de PseudoLab (port Rust).
//!
//! Modos:
//!   pseudolab-cli <archivo.psc> [--input=valor]... [--flag=1]...
//!   pseudolab-cli <archivo.psc> --debug-line
//!
//! Contrato de salida idéntico al harness run-one.js del original:
//! errores de parseo como "=== Line N: SynError C", de ejecución como
//! "=== Line N: ExeError C"; la salida del programa se imprime cruda.

use pseudolab_core::interp::{Interpreter, Lang};
use pseudolab_core::io::{BufferedIo, RunError, Suspended};
use std::env;
use std::fs;
use std::process;

fn main() {
    let args: Vec<String> = env::args().skip(1).collect();
    if args.is_empty() {
        eprintln!("Uso: pseudolab-cli <archivo.psc> [--input=valor]... [--flag=1]...");
        process::exit(2);
    }
    let path = &args[0];
    let dbg = args.iter().any(|a| a == "--debug-line");
    let mut inputs: Vec<Vec<u8>> = Vec::new();
    let mut lang = Lang::default();
    for a in &args[1..] {
        if let Some(eq) = a.find('=') {
            let clave = a[..eq].trim_start_matches('-');
            let valor = &a[eq + 1..];
            if clave == "input" {
                inputs.push(valor.as_bytes().to_vec());
            } else if clave != "debug-line" {
                lang.aplicar_flag(clave, valor == "1" || valor == "true");
            }
        }
    }
    let source = match fs::read(path) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("No se puede leer {}: {}", path, e);
            process::exit(2);
        }
    };
    if dbg {
        for (i, line) in source.split(|&b| b == b'\n').enumerate() {
            let mut l = line.to_vec();
            if l.last() == Some(&b'\r') {
                l.pop();
            }
            println!("--- linea {} {}", i + 1, pseudolab_core::parser::debug_line(&l));
        }
        return;
    }
    let io = BufferedIo::new(inputs);
    let mut inter = Interpreter::new(Box::new(io), Some(lang));
    match inter.load(&source) {
        Ok(()) => {
            if !inter.parse_errors.is_empty() {
                let mut out = String::new();
                for pe in &inter.parse_errors {
                    out.push_str(&format!("=== Line {}: SynError {}\n", pe.linea, pe.code));
                }
                print!("{}", out);
                process::exit(1);
            }
            match inter.run() {
                Ok(()) => {}
                Err(RunError::PSeint(e)) => {
                    use std::io::Write;
                    std::io::stdout()
                        .write_all(&inter.output_text())
                        .unwrap();
                    println!("=== Line {}: ExeError {}", e.linea, e.code);
                    process::exit(1);
                }
                Err(RunError::Suspend(s)) => {
                    use std::io::Write;
                    std::io::stdout()
                        .write_all(&inter.output_text())
                        .unwrap();
                    if let Suspended::NeedInput = s {
                        println!("=== Line {}: ExeError 214", inter.current_user_line);
                    }
                }
            }
            let out = inter.output_text();
            use std::io::Write;
            std::io::stdout().write_all(&out).unwrap();
        }
        Err(e) => {
            let (linea, is_syntax, code) = match &e {
                RunError::PSeint(pe) => (pe.linea, pe.is_syntax, pe.code),
                RunError::Suspend(_) => (0, false, 0),
            };
            println!(
                "=== Line {}: {} {}",
                linea,
                if is_syntax { "SynError" } else { "ExeError" },
                code
            );
            process::exit(1);
        }
    }
}
