//! Serves the fixture forms to an app that runs by hand, as the recipe `applier.md` of the project
//! skill `verify-findsyoujobs` does. It prints its address, then 1 line of JSON for each form it
//! receives. It ends when its input ends:
//!
//! `sleep 3600 | cargo run -p findsyoujobs-fake-ats --example serve`

use std::error::Error;
use std::io;

use findsyoujobs_fake_ats::FakeAts;
use serde_json::json;

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<(), Box<dyn Error>> {
    let fake = FakeAts::start().await?;
    println!("{}", fake.posting("greenhouse", "open"));
    let mut input = tokio::task::spawn_blocking(|| io::copy(&mut io::stdin(), &mut io::sink()));
    let mut told = 0;
    loop {
        tokio::select! {
            ended = &mut input => return Ok(ended?.map(drop)?),
            came = fake.until_sent(told + 1) => came?,
        }
        for sent in fake.sent().iter().skip(told) {
            let files = sent.files.iter().map(|file| {
                json!({ "field": file.field, "name": file.name, "type": file.kind, "bytes": file.bytes.len() })
            });
            let files: Vec<_> = files.collect();
            println!(
                "{}",
                json!({ "path": sent.path, "fields": sent.fields, "files": files })
            );
            told += 1;
        }
    }
}
