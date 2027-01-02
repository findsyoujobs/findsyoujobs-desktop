//! Serves a mailbox to an app that runs by hand, as the recipe `mail.md` of the project skill
//! `verify-findsyoujobs` does:
//!
//! `cargo run -p findsyoujobs-fake-mail --example serve -- <authority file> <address> <password>`
//!
//! It writes its certificate to the authority file, prints its port, and then follows each line of
//! its input until the input ends. `deliver <name>` puts the mail `fixtures/mail/<name>.eml` in the
//! inbox, as if it came now. `folder <name>` adds an empty folder. `refuse` makes it refuse every
//! sign-in, and `accept` ends that.

use std::error::Error;
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};
use std::{env, fs, io};

use findsyoujobs_fake_mail::FakeMail;

fn follow(fake: &FakeMail, line: &str) -> Result<(), Box<dyn Error>> {
    match line.split_once(' ') {
        Some(("deliver", name)) => {
            let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/mail");
            let raw = fs::read(folder.join(format!("{name}.eml")))?;
            let now = SystemTime::now().duration_since(UNIX_EPOCH)?.as_millis();
            fake.deliver("INBOX", i64::try_from(now)?, &raw)?;
        }
        Some(("folder", name)) => fake.add_folder(name, ""),
        _ if line == "refuse" => fake.refuse(Some("[AUTHENTICATIONFAILED] Invalid credentials")),
        _ if line == "accept" => fake.refuse(None),
        _ => return Err(format!("{line:?} is none of its 4 commands").into()),
    }
    Ok(())
}

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<(), Box<dyn Error>> {
    let arguments: Vec<String> = env::args().skip(1).collect();
    let [authority, address, password] = &arguments[..] else {
        return Err("it takes an authority file, an address and a password".into());
    };
    let fake = FakeMail::start(address, password).await?;
    fs::write(authority, fake.authority())?;
    println!("{}", fake.port());
    let mut line = String::new();
    loop {
        let read = tokio::task::spawn_blocking(move || {
            line.clear();
            io::stdin().read_line(&mut line).map(|read| (read, line))
        });
        let (read, said) = read.await??;
        if read == 0 {
            return Ok(());
        }
        if let Err(error) = follow(&fake, said.trim()) {
            eprintln!("{error}");
        }
        line = said;
    }
}
