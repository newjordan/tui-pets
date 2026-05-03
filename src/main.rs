mod config;
mod pet;
mod render;
mod runtime;

use config::Config;
use std::error::Error;

fn main() -> Result<(), Box<dyn Error>> {
    let config = Config::parse()?;
    runtime::run(config)
}

