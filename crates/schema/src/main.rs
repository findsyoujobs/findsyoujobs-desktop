use std::error::Error;

use findsyoujobs_core::dispatch::ACTIONS;
use findsyoujobs_schema::contract;

fn main() -> Result<(), Box<dyn Error>> {
    let mut args = std::env::args().skip(1);
    let (Some(path), None) = (args.next(), args.next()) else {
        return Err("usage: findsyoujobs-schema <path of schema.json>".into());
    };
    let text = serde_json::to_string_pretty(&contract(ACTIONS)?)?;
    std::fs::write(&path, format!("{text}\n"))
        .map_err(|error| format!("could not write {path}: {error}"))?;
    Ok(())
}
