"""Makes each read of a provider's key take 0 to 30 ms, at random."""
import pathlib

path = pathlib.Path("crates/core/src/secrets.rs")
text = path.read_text()
start = "        tokio::task::spawn_blocking(move || {\n"
assert text.count(start) == 1
wait = """            let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap();
            std::thread::sleep(std::time::Duration::from_micros(u64::from(now.subsec_micros()) * 7919 % 30_000));
"""
path.write_text(text.replace(start, start + wait))
