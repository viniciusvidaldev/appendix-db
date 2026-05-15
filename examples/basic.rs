use appendix::Appendix;
use std::fs;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let path = "data/basic.db";
    let _ = fs::remove_file(path);

    let db = Appendix::open(path)?;

    db.set("greeting", b"hello")?;
    db.set("user", b"alice")?;

    let greeting = db.get("greeting").unwrap();
    let user = db.get("user").unwrap();
    println!("greeting = {}", String::from_utf8_lossy(&greeting));
    println!("user     = {}", String::from_utf8_lossy(&user));

    db.delete("greeting")?;
    println!("greeting after delete = {:?}", db.get("greeting"));

    Ok(())
}
