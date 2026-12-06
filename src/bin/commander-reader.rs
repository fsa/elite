use std::env;
use std::process;
use commander::{State, Equipment};
use std::error::Error;

#[path = "../commander/mod.rs"]
mod commander;

fn main() -> Result<(), Box<dyn Error>> {
    let mut args = env::args();

    let program = args
    .next()
    .and_then(|path| {
        std::path::Path::new(&path)
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
    })
    .unwrap_or_else(|| "commander-reader".to_string());

    let path = args.next().unwrap_or_else(|| {
        eprintln!("Usage: {program} <save-file>");
        process::exit(1);
    });

    let commander = State::load(&path)?;

    println!("Pilot: {}", commander.pilot_name());
    if commander.is_cobra_mk4() {
        println!("Ship: Cobra Mk IV");
    };
    println!("Galaxy: {}", commander.galaxy_number());
    println!("Legal status: {}", commander.legal_status());
    println!("Hyperjumps: {}", commander.hyperjumps());
    println!("Mission pending: {}", commander.mission_pending());
    println!("Credits: {}", commander.credits());
    println!("Fuel: {} LY", commander.fuel());
    println!("Missiles: {}", commander.missiles());
    println!("Free cargo: {}", commander.free_cargo());
    println!("Market Seed: {}", commander.market_seed());
    println!();

    println!("Cargo");
    println!("-------------------------");
    for (commodity, quantity) in commander.cargo() {
        println!("{commodity:<20}{quantity:>4}");
    }
    println!();

    println!("Market");
    println!("-------------------------");
    for (commodity, quantity) in commander.market() {
        println!("{commodity:<20}{quantity:>4}");
    }
    println!();

    println!("\nEquipment\n-------------------------");
    if commander.has_ecm_system_jammer() {
        println!("E.C.M. System Jammer");
    }
    for (equipment, quantity) in commander.equipment() {
        if equipment==Equipment::LargeCargoBay {
            continue;
        }
        let name = if equipment == Equipment::EcmSystem && commander.has_ecm_system_jammer() {
            "E.C.M. System Jammer"
        } else {
            equipment.name()
        };
        if commander.is_cobra_mk4() {
            println!("{quantity} {name}");
        } else {
            println!("{name}");
        }
    }
    if commander.has_cloaking_device() {
        println!("Cloaking Device");
    }

    Ok(())
}
