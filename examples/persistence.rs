use appendix::Appendix;
use std::fs;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let path = "data/persistence.db";
    let _ = fs::remove_file(path);

    {
        let db = Appendix::open(path)?;
        db.set("k1", b"v1")?;
        db.set("k2", b"v2")?;
        db.delete("k1")?;
        println!("first session: set k1, set k2, deleted k1");
    }

    let db = Appendix::open(path)?;
    println!("after reopen: k1 = {:?}", db.get("k1"));
    println!("after reopen: k2 = {}", String::from_utf8_lossy(&db.get("k2").unwrap()));

    Ok(())
}
