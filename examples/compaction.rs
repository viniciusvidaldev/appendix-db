use appendix::Appendix;
use std::fs;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let path = "data/compaction.db";
    let _ = fs::remove_file(path);

    let db = Appendix::open(path)?;

    for round in 0..10 {
        for i in 0..100 {
            db.set(&format!("k{i:03}"), format!("r{round}_v{i}").as_bytes())?;
        }
    }
    for i in 0..50 {
        db.delete(&format!("k{i:03}"))?;
    }

    let before = fs::metadata(path)?.len();
    db.compact()?;
    let after = fs::metadata(path)?.len();

    println!("before compact: {before} bytes");
    println!("after compact:  {after} bytes");
    println!("shrunk by {:.1}x", before as f64 / after as f64);

    Ok(())
}
