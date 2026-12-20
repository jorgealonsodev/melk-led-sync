//! Bounded read-only BLE discovery example (PRD §7 F2).
//!
//! Without `--details` it prints aggregate counts only, never device names,
//! addresses or signal values. With `--details` it prints each compatible
//! light's terminal-escaped name, address, RSSI and tested/untested status
//! locally. It never pairs, connects, writes or turns Bluetooth on.
//!
//! ```sh
//! cargo run -p melk-led-sync-ble --example scan -- 5
//! cargo run -p melk-led-sync-ble --example scan -- 5 --details
//! ```

use std::time::Duration;

use melk_led_sync_ble::{discover, format_details};

const USAGE: &str = "usage: scan [SECONDS] [--details]";

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut seconds = 5_u64;
    let mut details = false;
    let mut duration_set = false;
    for argument in std::env::args().skip(1) {
        match argument.as_str() {
            "--details" => details = true,
            "-h" | "--help" => {
                println!("{USAGE}");
                return Ok(());
            }
            _ if argument.starts_with('-') => {
                return Err(format!("unknown option; {USAGE}").into());
            }
            _ => {
                if duration_set {
                    return Err(format!("unexpected extra argument; {USAGE}").into());
                }
                seconds = argument
                    .parse()
                    .map_err(|_| "invalid scan duration: expected whole seconds")?;
                duration_set = true;
            }
        }
    }
    if !(1..=60).contains(&seconds) {
        return Err(format!("scan duration must be between 1 and 60 seconds; {USAGE}").into());
    }

    let lights = discover(Duration::from_secs(seconds)).await?;
    if details {
        for line in format_details(&lights) {
            println!("{line}");
        }
    }
    let tested = lights.iter().filter(|light| light.is_tested()).count();
    let untested = lights.iter().filter(|light| !light.is_tested()).count();
    let missing_rssi = lights.iter().filter(|light| light.rssi.is_none()).count();
    println!(
        "scan complete: compatible={} tested={} untested={} missing_rssi={}",
        lights.len(),
        tested,
        untested,
        missing_rssi
    );
    Ok(())
}
