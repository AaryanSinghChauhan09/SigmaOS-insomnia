use insomnia::*;
use std::collections::BTreeMap;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let path = args.get(1).cloned().unwrap_or_else(|| {
        // look for common export locations
        let home = std::env::var("HOME").unwrap_or_default();
        for c in [
            format!("{home}/insomnia-export.json"),
            format!("{home}/Downloads/insomnia.json"),
        ] {
            if std::path::Path::new(&c).exists() {
                return c;
            }
        }
        String::new()
    });
    if path.is_empty() {
        println!("usage: SigmaOS-insomnia <export.json>");
        return;
    }
    let text = match std::fs::read_to_string(&path) {
        Ok(t) => t,
        Err(e) => {
            eprintln!("read {path}: {e}");
            return;
        }
    };
    let rs = parse_export(&text);
    println!("{}: {} resources", path, rs.len());
    let mut counts: BTreeMap<String, usize> = BTreeMap::new();
    for r in &rs {
        *counts.entry(format!("{:?}", r.ty)).or_default() += 1;
    }
    for (t, n) in &counts {
        println!("  {t}: {n}");
    }
    for r in rs.iter().filter(|r| r.ty == ResType::Request).take(15) {
        println!(
            "  {} {} {}",
            r.method.as_deref().unwrap_or("?"),
            r.name,
            r.url.as_deref().unwrap_or("")
        );
    }
}
