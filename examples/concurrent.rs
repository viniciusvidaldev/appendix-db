use appendix::Appendix;
use std::fs;
use std::thread;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let path = "data/concurrent.db";
    let _ = fs::remove_file(path);

    let db = Appendix::open(path)?;

    thread::scope(|s| {
        let db = &db;
        for t in 0..4 {
            s.spawn(move || {
                for i in 0..250 {
                    let key = format!("t{t}_k{i:03}");
                    let value = format!("t{t}_v{i}");
                    db.set(&key, value.as_bytes()).unwrap();
                }
            });
        }
        for t in 0..4 {
            s.spawn(move || {
                for i in 0..250 {
                    let _ = db.get(&format!("t{t}_k{i:03}"));
                }
            });
        }
    });

    let mut count = 0;
    for t in 0..4 {
        for i in 0..250 {
            if db.get(&format!("t{t}_k{i:03}")).is_some() {
                count += 1;
            }
        }
    }
    println!("{count} keys present after 4 writer + 4 reader threads");

    Ok(())
}
