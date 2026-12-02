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

/// nombre de flag del .arg original -> campo de Lang.
fn aplicar_flag(lang: &mut Lang, nombre: &str, valor: bool) {
    match nombre {
        "integer_only_switch" => lang.integer_only_switch = valor,
        "force_define_vars" => lang.force_define_vars = valor,
        "force_init_vars" => lang.force_init_vars = valor,
        "force_semicolon" => lang.force_semicolon = valor,
        "base_zero_arrays" => lang.base_zero_arrays = valor,
        "allow_concatenation" => lang.allow_concatenation = valor,
        "allow_dinamyc_dimensions" => lang.allow_dynamic_dimensions = valor,
        "overload_equal" => lang.overload_equal = valor,
        "coloquial_conditions" => lang.coloquial_conditions = valor,
        "lazy_syntax" => lang.lazy_syntax = valor,
        "word_operators" => lang.word_operators = valor,
        "enable_user_functions" => lang.enable_user_functions = valor,
        "enable_string_functions" => lang.enable_string_functions = valor,
        "deduce_negative_for_step" => lang.deduce_negative_step = valor,
        "allow_accents" => lang.allow_accents = valor,
        "allow_repeat_while" => lang.allow_repeat_while = valor,
        "allow_for_each" => lang.allow_for_each = valor,
        "protect_for_counter" => lang.protect_for_counter = valor,
        _ => {}
    }
}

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
                aplicar_flag(&mut lang, clave, valor == "1" || valor == "true");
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
