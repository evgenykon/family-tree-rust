//! CLI: `at5 summary|dump|layout <file.at5> [out.json]`

use std::process::ExitCode;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.len() < 2 {
        eprintln!("usage: at5 <summary|dump|layout> <file.at5> [out.json]");
        return ExitCode::from(2);
    }
    let cmd = args[0].as_str();
    let path = std::path::Path::new(&args[1]);
    match cmd {
        "summary" => match at5::parse_at5(path) {
            Ok(ds) => {
                println!("format: {}", ds.format);
                println!("persons: {}", ds.persons.len());
                println!("families: {}", ds.families.len());
                println!("documents: {}", ds.documents.len());
                println!("--- first persons ---");
                for p in ds.persons.iter().take(15) {
                    let b = p.birth.as_ref().map(|d| d.text.clone()).unwrap_or_default();
                    let d = p.death.as_ref().map(|d| d.text.clone()).unwrap_or_default();
                    println!(
                        "#{} [{}] {} {}–{} (отец: {:?}, мать: {:?}, дети: {:?})",
                        p.id,
                        match p.sex {
                            at5::Sex::M => "м",
                            at5::Sex::F => "ж",
                            at5::Sex::U => "?",
                        },
                        p.display_name,
                        b,
                        d,
                        p.father,
                        p.mother,
                        p.children
                    );
                }
                println!("--- families ---");
                for f in ds.families.iter().take(15) {
                    println!(
                        "F{}: {:?} + {:?} -> {:?}",
                        f.id, f.husband, f.wife, f.children
                    );
                }
                ExitCode::SUCCESS
            }
            Err(e) => {
                eprintln!("error: {e}");
                ExitCode::from(1)
            }
        },
        "dump" => match at5::load_tree_json(path) {
            Ok(json) => {
                if let Some(out) = args.get(2) {
                    if let Err(e) = std::fs::write(out, json) {
                        eprintln!("write error: {e}");
                        return ExitCode::from(1);
                    }
                    println!("written {}", out);
                } else {
                    println!("{}", json);
                }
                ExitCode::SUCCESS
            }
            Err(e) => {
                eprintln!("error: {e}");
                ExitCode::from(1)
            }
        },
        "layout" => match at5::load_tree(path) {
            Ok(tree) => {
                println!("layout: {}x{}", tree.layout.width, tree.layout.height);
                for n in tree.layout.nodes.iter().take(20) {
                    println!(
                        "#{} gen {} x={} y={}",
                        n.id, n.generation, n.x, n.y
                    );
                }
                ExitCode::SUCCESS
            }
            Err(e) => {
                eprintln!("error: {e}");
                ExitCode::from(1)
            }
        },
        other => {
            eprintln!("unknown command: {other}");
            ExitCode::from(2)
        }
    }
}
