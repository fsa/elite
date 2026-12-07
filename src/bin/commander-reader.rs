use std::env;
use std::process;
use commander::{State, Equipment, MemoryStorage};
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

    let storage = MemoryStorage::load(path)?;
    let commander = State::new(storage);

    // #00-#0A
    println!("Pilot: {}", commander.pilot_name());

    // #0B
    println!("Legal status: {}", commander.legal_status());

    // #0C-#OE
    println!("Rating: {}", commander.rating().name());
    println!("Rating Points: {} Hex:{:02X?}", commander.rating_points(), commander.rating_data());
    if let Some(rank) = commander.rank() {
        println!("Rank: {rank}");
    }

    // #0F-10
    println!("Hyperjumps: {}", commander.hyperjumps());
    println!("Mission pending: {}", commander.mission_pending());

    // #11
    println!("Galaxy: {}", commander.galaxy_number());

    // #12-#15
    println!("Credits: {}", commander.credits());

    // #16
    println!("Market Seed: {}", commander.market_seed());

    // #17-#27
    println!("\nCargo\n-------------------------");
    for (commodity, quantity) in commander.cargo() {
        println!("{commodity:<20}{quantity:>4}");
    }

    // #28
    println!("\nFree cargo space: {} t", commander.free_cargo());

    // #29-#2C
    println!("\nWeapon\n-------------------------");
    for laser in commander.lasers() {
        println!("{laser}");
    }
    // #2F
    println!("Missiles: {}", commander.missiles());

    // #2D
    println!("\nMission 1 State: {}", commander.mission1_state());

    // #2E
    println!("Fuel: {} LY", commander.fuel());

    // #30-#39
    println!("\nEquipment\n-------------------------");
    for (equipment, quantity) in commander.equipment() {
        if quantity==0 {
            continue;
        }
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

    // #3A
    if commander.is_cobra_mk4() {
        println!("\nShip: Cobra Mk IV");
    };

    // #3B
    //println!()

    // #3C-#41
    println!("\nGalaxy Seed: {:02X?}", commander.galaxy_seed());

    // #42-47
    println!("Planet Data: {:02X?}", commander.planet_data());
    println!("Planet Coords: {}, {}", commander.planet_x(), commander.planet_y());

    // #48
    println!("Planet Tech. Level: {}", commander.planet_tech_level());

    // #49
    println!("Planet Goverment Type ID: {}", commander.planet_government());

    // #4A-#5A
    println!("\nMarket\n-------------------------");
    for (commodity, quantity) in commander.market() {
        println!("{commodity:<20}{quantity:>4}");
    }

    // #5B
    println!("\nMission 3 State: {}", commander.mission3_state());
    println!("Mission 3 Station Destroyed: {}", commander.mission3_station_destroyed());

    // #5C
    println!("\nMission 1 Flag: {}", commander.mission1_flag());
    println!("Mission 2 Flag: {}", commander.mission2_flag());
    println!("Mission 3 Flag: {}", commander.mission3_flag());
    println!("Mission 3 Completed: {}", commander.mission3_completed());
    println!("No Trade Flag/Refugees: {}", commander.no_trade());

    // #5D-#65
    println!("\nSun Coordinates: {:02X?}", commander.sun_coordinates());

    Ok(())
}
